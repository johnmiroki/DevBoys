use std::collections::HashMap;
use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yaml_rust2::parser::{Event, Parser, Tag};
use yaml_rust2::scanner::TScalarStyle;

use crate::json_text::{self, Json, JsonError};
use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonYamlConverter",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0109}'),
        strings: "JsonYamlConverter",
        accepted_data_types: &[data_types::JSON, data_types::YAML],
    },
    invoke,
};

/// Arrays nested deeper than this are rejected when converting JSON, like the original.
const MAX_ARRAY_DEPTH: usize = 10;

const ENGLISH: &[(&str, &str)] = &[
    ("InvalidJson", "<Invalid JSON data>"),
    ("InvalidYaml", "<Invalid Yaml data>"),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Conversion {
    #[default]
    JsonToYaml,
    YamlToJson,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    pub conversion: Conversion,
    /// The GUI offers `twoSpaces` and `fourSpaces`; other values fail like in the original.
    pub indentation: Indentation,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
    /// `InvalidJson`/`InvalidYaml` keys, or a parser error passed through as text.
    /// The original shows it in the output box.
    pub error: Option<Message>,
}

pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    match convert_text(&request.input, request.conversion, request.indentation) {
        Ok(output) => ConvertResponse { output, error: None },
        Err(error) => ConvertResponse {
            output: String::new(),
            error: Some(error),
        },
    }
}

pub fn convert_text(input: &str, conversion: Conversion, indentation: Indentation) -> Result<String, Message> {
    match conversion {
        Conversion::JsonToYaml => {
            json_to_yaml(input, indentation).map_err(|e| e.unwrap_or(Message::key("InvalidJson")))
        }
        Conversion::YamlToJson => {
            yaml_to_json(input, indentation).map_err(|e| e.unwrap_or(Message::key("InvalidYaml")))
        }
    }
}

fn indent_width(indentation: Indentation) -> Option<usize> {
    match indentation {
        Indentation::TwoSpaces => Some(2),
        Indentation::FourSpaces => Some(4),
        Indentation::OneTab | Indentation::Minified => None,
    }
}

/// Converts JSON to YAML. `Err(None)` means the generic "invalid JSON" message; `Err(Some(_))`
/// carries the parser error.
pub fn json_to_yaml(input: &str, indentation: Indentation) -> Result<String, Option<Message>> {
    if input.trim().is_empty() {
        return Err(None);
    }
    let escapes = UnicodeEscapes::protect(input);
    let value = json_text::parse_json(&json_text::strip_comments(&escapes.text)).map_err(|error| {
        Some(Message::text(match error {
            JsonError::Syntax(error) => error.to_string(),
            JsonError::TooDeep => format!(
                "The maximum configured depth of {} has been exceeded.",
                json_text::MAX_DEPTH
            ),
        }))
    })?;
    if matches!(value, Json::Null | Json::String(_))
        || array_depth(&value) > MAX_ARRAY_DEPTH
        || !numbers_fit_decimal(&value)
    {
        return Err(None);
    }
    let indent = indent_width(indentation).ok_or(None)?;
    let mut yaml = String::new();
    YamlEmitter { indent, out: &mut yaml }.emit_root(&value);
    Ok(escapes.restore(&yaml))
}

/// The original reads numbers as `decimal` and fails on any it cannot hold.
fn numbers_fit_decimal(value: &Json) -> bool {
    match value {
        Json::Number(text) => json_text::dotnet_decimal_text(text).is_some(),
        Json::Array(items) => items.iter().all(numbers_fit_decimal),
        Json::Object(members) => members.iter().all(|(_, value)| numbers_fit_decimal(value)),
        _ => true,
    }
}

/// The deepest number of arrays enclosing a non-null value.
fn array_depth(value: &Json) -> usize {
    match value {
        Json::Array(items) => items
            .iter()
            .filter(|item| !matches!(item, Json::Null))
            .map(|item| 1 + array_depth(item))
            .max()
            .unwrap_or(0),
        Json::Object(members) => members.iter().map(|(_, value)| array_depth(value)).max().unwrap_or(0),
        _ => 0,
    }
}

/// `\uXXXX` escapes are kept verbatim in the YAML output, as the original does, by swapping
/// them for placeholders before parsing.
struct UnicodeEscapes {
    text: String,
    prefix: String,
    originals: Vec<String>,
}

impl UnicodeEscapes {
    fn protect(input: &str) -> Self {
        let mut prefix = String::from("DevToysEscape");
        while input.contains(&prefix) {
            prefix.push('X');
        }
        let chars: Vec<char> = input.chars().collect();
        let mut text = String::with_capacity(input.len());
        let mut originals = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '\\' {
                let is_unicode_escape = chars.get(i + 1) == Some(&'u')
                    && chars.len() >= i + 6
                    && chars[i + 2..i + 6].iter().all(char::is_ascii_hexdigit);
                if is_unicode_escape {
                    text.push_str(&format!("{prefix}{}_", originals.len()));
                    originals.push(chars[i..i + 6].iter().collect());
                    i += 6;
                } else {
                    text.push(chars[i]);
                    text.extend(chars.get(i + 1));
                    i += 2;
                }
                continue;
            }
            text.push(chars[i]);
            i += 1;
        }
        UnicodeEscapes {
            text,
            prefix,
            originals,
        }
    }

    fn restore(&self, output: &str) -> String {
        self.originals
            .iter()
            .enumerate()
            .fold(output.to_owned(), |text, (i, original)| {
                text.replace(&format!("{}{i}_", self.prefix), original)
            })
    }
}

/// Writes block-style YAML laid out like YamlDotNet with indented sequences: children are indented
/// by `indent`, a sequence under a key is indented too, and a mapping inside a sequence starts on
/// the dash line (`-   key: value` with four spaces).
struct YamlEmitter<'a> {
    indent: usize,
    out: &'a mut String,
}

impl YamlEmitter<'_> {
    fn emit_root(&mut self, value: &Json) {
        match value {
            Json::Object(members) if !members.is_empty() => self.emit_map(members, 0, false),
            Json::Array(items) if !items.is_empty() => self.emit_seq(items, 0, false),
            scalar => {
                self.out.push_str(&yaml_scalar(scalar));
                self.out.push('\n');
            }
        }
    }

    fn emit_map(&mut self, members: &[(String, Json)], column: usize, inline_first: bool) {
        for (i, (key, value)) in members.iter().enumerate() {
            if i > 0 || !inline_first {
                self.pad(column);
            }
            self.out.push_str(&yaml_string(key));
            self.out.push(':');
            match value {
                Json::Object(child) if !child.is_empty() => {
                    self.out.push('\n');
                    self.emit_map(child, column + self.indent, false);
                }
                Json::Array(items) if !items.is_empty() => {
                    self.out.push('\n');
                    self.emit_seq(items, column + self.indent, false);
                }
                scalar => {
                    self.out.push(' ');
                    self.out.push_str(&yaml_scalar(scalar));
                    self.out.push('\n');
                }
            }
        }
    }

    fn emit_seq(&mut self, items: &[Json], column: usize, inline_first: bool) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 || !inline_first {
                self.pad(column);
            }
            self.out.push('-');
            match item {
                Json::Object(child) if !child.is_empty() => {
                    self.pad(self.indent - 1);
                    self.emit_map(child, column + self.indent, true);
                }
                Json::Array(children) if !children.is_empty() => {
                    self.pad(self.indent - 1);
                    self.emit_seq(children, column + self.indent, true);
                }
                scalar => {
                    self.out.push(' ');
                    self.out.push_str(&yaml_scalar(scalar));
                    self.out.push('\n');
                }
            }
        }
    }

    fn pad(&mut self, width: usize) {
        self.out.extend(std::iter::repeat_n(' ', width));
    }
}

fn yaml_scalar(value: &Json) -> String {
    match value {
        Json::Null => "null".into(),
        Json::Bool(flag) => flag.to_string(),
        Json::Number(text) => json_text::dotnet_decimal_text(text).unwrap_or_default(),
        Json::String(text) => yaml_string(text),
        Json::Array(_) => "[]".into(),
        Json::Object(_) => "{}".into(),
    }
}

/// Writes a string plain when YAML reads it back as the same string, otherwise quoted.
fn yaml_string(text: &str) -> String {
    if is_plain_safe(text) {
        return text.to_owned();
    }
    if text.chars().all(|c| is_printable(c) && c != '\n' && c != '\r') {
        return format!("'{}'", text.replace('\'', "''"));
    }
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            '\0' => quoted.push_str("\\0"),
            c if is_printable(c) => quoted.push(c),
            c if (c as u32) <= 0xFF => quoted.push_str(&format!("\\x{:02X}", c as u32)),
            c => quoted.push_str(&format!("\\u{:04X}", c as u32)),
        }
    }
    quoted.push('"');
    quoted
}

fn is_printable(c: char) -> bool {
    matches!(c as u32, 0x9 | 0xA | 0xD | 0x20..=0x7E | 0x85 | 0xA0..=0xD7FF | 0xE000..=0xFFFD | 0x10000..)
        && c != '\u{FEFF}'
}

fn is_plain_safe(text: &str) -> bool {
    let Some(first) = text.chars().next() else {
        return false;
    };
    let second = text.chars().nth(1);
    let starts_with_indicator = match first {
        '-' | '?' | ':' => second.is_none_or(|c| c == ' ' || c == '\t'),
        ',' | '[' | ']' | '{' | '}' | '#' | '&' | '*' | '!' | '|' | '>' | '\'' | '"' | '%' | '@' | '`' => true,
        _ => false,
    };
    !starts_with_indicator
        && !text.starts_with([' ', '\t'])
        && !text.ends_with([' ', '\t', ':'])
        && !text.starts_with("---")
        && !text.starts_with("...")
        && !text.contains(": ")
        && !text.contains(":\t")
        && !text.contains(" #")
        && !text.contains("\t#")
        && text
            .chars()
            .all(|c| is_printable(c) && !matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
        && !resolves_to_non_string(text)
}

/// Whether a plain scalar would be read as null, a boolean or a number by YAML 1.1 or 1.2 readers.
fn resolves_to_non_string(text: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "~", "null", "Null", "NULL", "yes", "Yes", "YES", "no", "No", "NO", "true", "True", "TRUE", "false", "False",
        "FALSE", "on", "On", "ON", "off", "Off", "OFF", "<<", "=",
    ];
    if KEYWORDS.contains(&text) {
        return true;
    }
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    if matches!(unsigned, ".inf" | ".Inf" | ".INF") || matches!(text, ".nan" | ".NaN" | ".NAN") {
        return true;
    }
    let radix_digits = |prefix: &str, radix: u32| {
        unsigned
            .strip_prefix(prefix)
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c == '_' || c.is_digit(radix)))
    };
    if radix_digits("0x", 16) || radix_digits("0o", 8) || radix_digits("0b", 2) {
        return true;
    }
    let mantissa_and_exponent = match unsigned.find(['e', 'E']) {
        Some(at) => {
            let exponent = unsigned[at + 1..]
                .strip_prefix(['-', '+'])
                .unwrap_or(&unsigned[at + 1..]);
            if exponent.is_empty() || !exponent.chars().all(|c| c.is_ascii_digit()) {
                return false;
            }
            &unsigned[..at]
        }
        None => unsigned,
    };
    let is_sexagesimal_part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit() || c == '_');
    let integer_and_fraction = mantissa_and_exponent
        .split_once('.')
        .unwrap_or((mantissa_and_exponent, ""));
    let integer_parts_ok = integer_and_fraction.0.split(':').all(is_sexagesimal_part)
        || (integer_and_fraction.0.is_empty() && mantissa_and_exponent.contains('.'));
    let fraction_ok = integer_and_fraction.1.chars().all(|c| c.is_ascii_digit() || c == '_');
    let has_digit = mantissa_and_exponent.chars().any(|c| c.is_ascii_digit());
    has_digit && integer_parts_ok && fraction_ok
}

/// A YAML node as the original reads it: plain scalars that look like decimals or booleans
/// become numbers and booleans, everything else stays a string.
#[derive(Debug, Clone, PartialEq)]
enum Node {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Seq(Vec<Node>),
    Map(Vec<(String, Node)>),
}

/// Pulls the parser's events one by one: its `load` recurses once per nesting level and overflows
/// the stack on deep block YAML before any limit could apply.
fn yaml_events(input: &str) -> Result<Vec<Event>, Option<Message>> {
    let mut parser = Parser::new_from_str(input);
    let mut events = Vec::new();
    let mut depth = 0usize;
    loop {
        let (event, _) = parser.next_token().map_err(|e| Some(Message::text(e.to_string())))?;
        match event {
            Event::StreamEnd => return Ok(events),
            Event::SequenceStart(..) | Event::MappingStart(..) => {
                depth += 1;
                if depth > MAX_YAML_DEPTH {
                    return Err(None);
                }
            }
            Event::SequenceEnd | Event::MappingEnd => depth = depth.saturating_sub(1),
            _ => {}
        }
        events.push(event);
    }
}

/// Converts YAML to indented JSON. `Err(None)` means the generic "invalid YAML" message.
pub fn yaml_to_json(input: &str, indentation: Indentation) -> Result<String, Option<Message>> {
    if input.trim().is_empty() {
        return Err(None);
    }
    let events = yaml_events(input)?;
    let documents = events.iter().filter(|e| matches!(e, Event::DocumentStart)).count();
    if documents != 1 {
        return Err(None);
    }
    let mut builder = NodeBuilder {
        events: events
            .into_iter()
            .filter(|e| !matches!(e, Event::StreamStart | Event::DocumentStart)),
        anchors: HashMap::new(),
        nodes: 0,
    };
    let root = builder.next_node(false, 0).ok().flatten().ok_or(None)?.node;
    if matches!(root, Node::Null | Node::String(_)) {
        return Err(None);
    }
    let indent = " ".repeat(indent_width(indentation).ok_or(None)?);
    let mut json = String::new();
    write_json(&root, &indent, 0, &mut json);
    Ok(json)
}

/// Building, writing and dropping nodes recurse once per level, so deeper YAML would overflow the
/// stack. The original has no limit of its own; this one is far beyond any real document.
const MAX_YAML_DEPTH: usize = 128;

/// Aliases copy their anchor, so a small document can expand without bound ("billion laughs").
const MAX_YAML_NODES: usize = 1_000_000;

/// The document is too deep or too large, or an alias names no anchor.
struct Unsupported;

struct Built {
    node: Node,
    height: usize,
    size: usize,
}

struct NodeBuilder<I: Iterator<Item = Event>> {
    events: I,
    anchors: HashMap<usize, Built>,
    nodes: usize,
}

impl<I: Iterator<Item = Event>> NodeBuilder<I> {
    /// `Ok(None)` at the end of a collection or of the document.
    fn next_node(&mut self, is_key: bool, depth: usize) -> Result<Option<Built>, Unsupported> {
        let (built, anchor) = match self.events.next() {
            Some(Event::Scalar(value, style, anchor, tag)) => {
                let node = resolve_scalar(value, style, tag.as_ref(), is_key);
                (
                    Built {
                        node,
                        height: 0,
                        size: 1,
                    },
                    anchor,
                )
            }
            Some(Event::Alias(anchor)) => {
                let Some(target) = self.anchors.get(&anchor) else {
                    return Err(Unsupported);
                };
                if depth + target.height > MAX_YAML_DEPTH {
                    return Err(Unsupported);
                }
                let built = Built {
                    node: target.node.clone(),
                    height: target.height,
                    size: target.size,
                };
                return self.count(built).map(Some);
            }
            Some(Event::SequenceStart(anchor, _)) => {
                if depth >= MAX_YAML_DEPTH {
                    return Err(Unsupported);
                }
                let (mut items, mut height, mut size) = (Vec::new(), 0, 1);
                while let Some(item) = self.next_node(false, depth + 1)? {
                    height = height.max(item.height);
                    size += item.size;
                    items.push(item.node);
                }
                let node = Node::Seq(items);
                (
                    Built {
                        node,
                        height: height + 1,
                        size,
                    },
                    anchor,
                )
            }
            Some(Event::MappingStart(anchor, _)) => {
                if depth >= MAX_YAML_DEPTH {
                    return Err(Unsupported);
                }
                let (mut entries, mut height, mut size): (Vec<(String, Node)>, usize, usize) = (Vec::new(), 0, 1);
                while let Some(key) = self.next_node(true, depth + 1)? {
                    let value = self.next_node(false, depth + 1)?.unwrap_or(Built {
                        node: Node::Null,
                        height: 0,
                        size: 1,
                    });
                    height = height.max(value.height);
                    size += key.size + value.size;
                    let key = key_text(&key.node);
                    match entries.iter_mut().find(|(existing, _)| *existing == key) {
                        Some(entry) => entry.1 = value.node,
                        None => entries.push((key, value.node)),
                    }
                }
                let node = Node::Map(entries);
                (
                    Built {
                        node,
                        height: height + 1,
                        size,
                    },
                    anchor,
                )
            }
            _ => return Ok(None),
        };
        let built = self.count(built)?;
        if anchor != 0 {
            let copy = Built {
                node: built.node.clone(),
                height: built.height,
                size: built.size,
            };
            self.anchors.insert(anchor, copy);
        }
        Ok(Some(built))
    }

    fn count(&mut self, built: Built) -> Result<Built, Unsupported> {
        self.nodes += built.size;
        if self.nodes > MAX_YAML_NODES {
            return Err(Unsupported);
        }
        Ok(built)
    }
}

fn resolve_scalar(value: String, style: TScalarStyle, tag: Option<&Tag>, is_key: bool) -> Node {
    let core_tag = tag
        .filter(|t| t.handle == "!!" || t.handle == "tag:yaml.org,2002:")
        .map(|t| t.suffix.as_str());
    match core_tag {
        Some("str") => return Node::String(value),
        Some("null") => return Node::Null,
        Some("bool") if value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false") => {
            return Node::Bool(value.eq_ignore_ascii_case("true"));
        }
        Some("int" | "float") => {
            if let Some(number) = normalize_decimal(&value) {
                return Node::Number(number);
            }
        }
        _ => {}
    }
    let plain = style == TScalarStyle::Plain;
    let quoted = matches!(style, TScalarStyle::SingleQuoted | TScalarStyle::DoubleQuoted);
    if plain && !is_key && matches!(value.as_str(), "" | "~" | "null" | "Null" | "NULL") {
        return Node::Null;
    }
    if plain && (value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false")) {
        return Node::Bool(value.eq_ignore_ascii_case("true"));
    }
    if !quoted && let Some(number) = normalize_decimal(&value) {
        return Node::Number(number);
    }
    Node::String(value)
}

/// Reads a .NET-`decimal`-like number (`-12.50`, `007`), keeping its scale as `decimal` does.
fn normalize_decimal(text: &str) -> Option<String> {
    let starts_like_number = text.starts_with(|c: char| c.is_ascii_digit() || c == '-');
    let text = text.trim_end();
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let valid = starts_like_number
        && (!integer.is_empty() || !fraction.is_empty())
        && integer.chars().all(|c| c.is_ascii_digit())
        && fraction.chars().all(|c| c.is_ascii_digit());
    if !valid {
        return None;
    }
    let integer = integer.trim_start_matches('0');
    let integer = if integer.is_empty() { "0" } else { integer };
    let is_zero = integer == "0" && fraction.chars().all(|c| c == '0');
    let sign = if negative && !is_zero { "-" } else { "" };
    Some(if fraction.is_empty() {
        format!("{sign}{integer}")
    } else {
        format!("{sign}{integer}.{fraction}")
    })
}

fn key_text(key: &Node) -> String {
    match key {
        Node::Null => String::new(),
        Node::Bool(true) => "True".into(),
        Node::Bool(false) => "False".into(),
        Node::Number(text) | Node::String(text) => text.clone(),
        Node::Seq(_) | Node::Map(_) => {
            let mut json = String::new();
            write_json(key, "", 0, &mut json);
            json.replace('\n', "")
        }
    }
}

/// Writes JSON laid out like Newtonsoft.Json's indented writer.
fn write_json(node: &Node, indent: &str, depth: usize, out: &mut String) {
    let newline_indent = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&indent.repeat(depth));
    };
    match node {
        Node::Null => out.push_str("null"),
        Node::Bool(flag) => out.push_str(&flag.to_string()),
        Node::Number(text) => out.push_str(text),
        Node::String(text) => out.push_str(&serde_json::to_string(text).unwrap_or_default()),
        Node::Seq(items) if items.is_empty() => out.push_str("[]"),
        Node::Map(entries) if entries.is_empty() => out.push_str("{}"),
        Node::Seq(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline_indent(out, depth + 1);
                write_json(item, indent, depth + 1, out);
            }
            newline_indent(out, depth);
            out.push(']');
        }
        Node::Map(entries) => {
            out.push('{');
            for (i, (key, value)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline_indent(out, depth + 1);
                out.push_str(&serde_json::to_string(key).unwrap_or_default());
                out.push_str(": ");
                write_json(value, indent, depth + 1, out);
            }
            newline_indent(out, depth);
            out.push('}');
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum CliConversion {
    #[value(name = "JsonToYaml", alias = "json-to-yaml")]
    JsonToYaml,
    #[value(name = "YamlToJson", alias = "yaml-to-json")]
    YamlToJson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum CliIndentation {
    #[value(name = "TwoSpaces", alias = "two-spaces")]
    TwoSpaces,
    #[value(name = "FourSpaces", alias = "four-spaces")]
    FourSpaces,
    #[value(name = "OneTab", alias = "one-tab")]
    OneTab,
    #[value(name = "Minified")]
    Minified,
}

/// Convert JSON data to YAML and vice versa.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Text or path to a file to convert from json or yaml ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Whether to convert from Json or Yaml.
    #[arg(short, long, value_enum, ignore_case = true)]
    conversion: CliConversion,
    /// Select which indentation you want to use.
    #[arg(long, value_enum, ignore_case = true, default_value = "TwoSpaces")]
    indentation: CliIndentation,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let conversion = match args.conversion {
        CliConversion::JsonToYaml => Conversion::JsonToYaml,
        CliConversion::YamlToJson => Conversion::YamlToJson,
    };
    let indentation = match args.indentation {
        CliIndentation::TwoSpaces => Indentation::TwoSpaces,
        CliIndentation::FourSpaces => Indentation::FourSpaces,
        CliIndentation::OneTab => Indentation::OneTab,
        CliIndentation::Minified => Indentation::Minified,
    };
    match convert_text(&input, conversion, indentation) {
        Ok(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{}", error.to_english(ENGLISH));
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    const TWO_SPACES_JSON: &str = include_str!("../tests/data/JsonYamlConverter/TwoSpaces.json");
    const TWO_SPACES_YAML: &str = include_str!("../tests/data/JsonYamlConverter/TwoSpaces.yaml");
    const FOUR_SPACES_JSON: &str = include_str!("../tests/data/JsonYamlConverter/FourSpaces.json");
    const FOUR_SPACES_YAML: &str = include_str!("../tests/data/JsonYamlConverter/FourSpaces.yaml");
    const INVALID_JSON: &str = include_str!("../tests/data/JsonYamlConverter/Invalid.json");
    const INVALID_YAML: &str = include_str!("../tests/data/JsonYamlConverter/Invalid.yaml");

    fn to_yaml(input: &str, indentation: Indentation) -> Result<String, Message> {
        convert_text(input, Conversion::JsonToYaml, indentation)
    }

    fn to_json(input: &str, indentation: Indentation) -> Result<String, Message> {
        convert_text(input, Conversion::YamlToJson, indentation)
    }

    fn assert_parser_error(result: Result<String, Message>) {
        match result {
            Err(Message::Text { text }) => assert!(!text.is_empty()),
            other => panic!("expected a parser error, got {other:?}"),
        }
    }

    #[test]
    fn helper_blank_json_fails_without_message() {
        for input in ["", " "] {
            assert_eq!(json_to_yaml(input, Indentation::FourSpaces), Err(None));
        }
    }

    #[test]
    fn helper_unsupported_indentation() {
        assert_eq!(json_to_yaml("{}", Indentation::Minified), Err(None));
        assert_eq!(yaml_to_json("a: 1", Indentation::OneTab), Err(None));
    }

    #[test]
    fn helper_invalid_json_reports_parser_error_before_indentation() {
        assert!(matches!(
            json_to_yaml("-", Indentation::Minified),
            Err(Some(Message::Text { .. }))
        ));
    }

    #[test]
    fn helper_converts_json_objects() {
        for indentation in [Indentation::TwoSpaces, Indentation::FourSpaces] {
            assert_eq!(
                to_yaml("{\r\n    \"key\": \"value\"\r\n  }", indentation).unwrap(),
                "key: value\n"
            );
            assert_eq!(
                to_yaml("{\r\n    \"key\": \"value\",\r\n    \"key2\": 1\r\n  }", indentation).unwrap(),
                "key: value\nkey2: 1\n"
            );
        }
    }

    #[test]
    fn helper_converts_json_root_arrays() {
        let single = "[\r\n  {\r\n    \"key\": \"value\"\r\n  }\r\n]";
        let double = "[\r\n  {\r\n    \"key\": \"value\",\r\n    \"key2\": 1\r\n  }\r\n]";
        assert_eq!(to_yaml(single, Indentation::TwoSpaces).unwrap(), "- key: value\n");
        assert_eq!(
            to_yaml(double, Indentation::TwoSpaces).unwrap(),
            "- key: value\n  key2: 1\n"
        );
        assert_eq!(to_yaml(single, Indentation::FourSpaces).unwrap(), "-   key: value\n");
        assert_eq!(
            to_yaml(double, Indentation::FourSpaces).unwrap(),
            "-   key: value\n    key2: 1\n"
        );
    }

    #[test]
    fn gui_blank_input_is_invalid() {
        for input in ["", " "] {
            assert_eq!(to_yaml(input, Indentation::TwoSpaces), Err(Message::key("InvalidJson")));
            assert_eq!(to_json(input, Indentation::TwoSpaces), Err(Message::key("InvalidYaml")));
        }
    }

    #[test]
    fn gui_invalid_json_shows_parser_error() {
        assert_parser_error(to_yaml("   bar { \"foo\": 123 }  ", Indentation::TwoSpaces));
    }

    #[test]
    fn gui_converts_json_to_yaml() {
        let input = "{\r\n  \"foo\": \"bar\",\r\n  \"fizz\": [\r\n     \"wizz\"\r\n  ]\r\n}";
        assert_eq!(
            to_yaml("  { \"foo\": \"bar\" }  ", Indentation::TwoSpaces).unwrap(),
            "foo: bar\n"
        );
        assert_eq!(
            to_yaml(input, Indentation::TwoSpaces).unwrap(),
            "foo: bar\nfizz:\n  - wizz\n"
        );
        assert_eq!(
            to_yaml(input, Indentation::FourSpaces).unwrap(),
            "foo: bar\nfizz:\n    - wizz\n"
        );
    }

    #[test]
    fn gui_invalid_yaml_shows_parser_error() {
        assert_parser_error(to_json(
            "'L' is an invalid start of a value. LineNumber: 0 | BytePositionInLine: 0.",
            Indentation::TwoSpaces,
        ));
    }

    #[test]
    fn gui_converts_yaml_to_json() {
        let input = "foo: bar\r\nfizz:\r\n - wizz\r\n\r\n";
        assert_eq!(
            to_json(input, Indentation::TwoSpaces).unwrap(),
            "{\n  \"foo\": \"bar\",\n  \"fizz\": [\n    \"wizz\"\n  ]\n}"
        );
        assert_eq!(
            to_json(input, Indentation::FourSpaces).unwrap(),
            "{\n    \"foo\": \"bar\",\n    \"fizz\": [\n        \"wizz\"\n    ]\n}"
        );
    }

    #[test]
    fn cli_converts_files() {
        assert_parser_error(to_yaml(INVALID_JSON, Indentation::TwoSpaces));
        assert_parser_error(to_json(INVALID_YAML, Indentation::TwoSpaces));
        assert_eq!(
            to_yaml(TWO_SPACES_JSON, Indentation::TwoSpaces).unwrap(),
            TWO_SPACES_YAML
        );
        assert_eq!(
            to_yaml(FOUR_SPACES_JSON, Indentation::FourSpaces).unwrap(),
            FOUR_SPACES_YAML
        );
        assert_eq!(
            to_json(TWO_SPACES_YAML, Indentation::TwoSpaces).unwrap(),
            TWO_SPACES_JSON
        );
        assert_eq!(
            to_json(FOUR_SPACES_YAML, Indentation::FourSpaces).unwrap(),
            FOUR_SPACES_JSON
        );
    }

    #[test]
    fn cli_keeps_unicode_escapes_and_characters() {
        assert_eq!(
            to_yaml("{\"Name\": \"Dor\\u00e9\"}", Indentation::TwoSpaces).unwrap(),
            "Name: Dor\\u00e9\n"
        );
        assert_eq!(
            to_yaml("{\"Name\": \"doré\"}", Indentation::TwoSpaces).unwrap(),
            "Name: doré\n"
        );
        assert_eq!(
            to_yaml("{\"a\": \"\\\\u0041\"}", Indentation::TwoSpaces).unwrap(),
            "a: \\u0041\n"
        );
    }

    #[test]
    fn cli_converts_yaml_text() {
        assert_eq!(
            to_json("foo: bar\r\nfizz:\r\n - wizz", Indentation::TwoSpaces).unwrap(),
            "{\n  \"foo\": \"bar\",\n  \"fizz\": [\n    \"wizz\"\n  ]\n}"
        );
    }

    #[test]
    fn cli_parses_original_option_spellings() {
        #[derive(clap::Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        let cli = Cli::try_parse_from([
            "jsonToYaml",
            "-i",
            "{}",
            "-c",
            "YamlToJson",
            "--indentation",
            "FourSpaces",
        ])
        .unwrap();
        assert_eq!(cli.args.conversion, CliConversion::YamlToJson);
        assert_eq!(cli.args.indentation, CliIndentation::FourSpaces);
        let cli = Cli::try_parse_from(["jsonToYaml", "-i", "{}", "--conversion", "jsontoyaml"]).unwrap();
        assert_eq!(cli.args.conversion, CliConversion::JsonToYaml);
        assert_eq!(cli.args.indentation, CliIndentation::TwoSpaces);
    }

    #[test]
    fn quotes_strings_that_would_change_meaning() {
        let json = r##"{"a": "123", "b": "true", "c": "", "d": "- x", "e": "a: b", "f": "it's", "g": "line\nbreak", "h": "null", "i": "1.5e3", "j": "plain text", "k": "#tag", "l": "0x1F"}"##;
        assert_eq!(
            to_yaml(json, Indentation::TwoSpaces).unwrap(),
            "a: '123'\nb: 'true'\nc: ''\nd: '- x'\ne: 'a: b'\nf: it's\ng: \"line\\nbreak\"\nh: 'null'\ni: '1.5e3'\nj: plain text\nk: '#tag'\nl: '0x1F'\n"
        );
    }

    #[test]
    fn writes_nested_structures() {
        let json = r#"{"list": [[1, 2], {"a": {"b": null}}, []], "empty": {}, "n": -1.25, "t": false}"#;
        assert_eq!(
            to_yaml(json, Indentation::TwoSpaces).unwrap(),
            "list:\n  - - 1\n    - 2\n  - a:\n      b: null\n  - []\nempty: {}\nn: -1.25\nt: false\n"
        );
        assert_eq!(
            to_yaml(json, Indentation::FourSpaces).unwrap(),
            "list:\n    -   - 1\n        - 2\n    -   a:\n            b: null\n    - []\nempty: {}\nn: -1.25\nt: false\n"
        );
    }

    #[test]
    fn yaml_output_reads_back_to_same_json() {
        let json =
            r##"{"a": ["x", "1", 1, true, "true", null, "", " lead", "a #b", {"k": "v: w"}], "b": {"c": "é\t"}}"##;
        for indentation in [Indentation::TwoSpaces, Indentation::FourSpaces] {
            let yaml = to_yaml(json, indentation).unwrap();
            let back = to_json(&yaml, Indentation::TwoSpaces).unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&back).unwrap(),
                serde_json::from_str::<Value>(json).unwrap(),
                "{yaml}"
            );
        }
    }

    #[test]
    fn rejects_json_scalars_and_deep_arrays() {
        assert_eq!(
            to_yaml("\"text\"", Indentation::TwoSpaces),
            Err(Message::key("InvalidJson"))
        );
        assert_eq!(
            to_yaml("null", Indentation::TwoSpaces),
            Err(Message::key("InvalidJson"))
        );
        assert_eq!(to_yaml("12", Indentation::TwoSpaces).unwrap(), "12\n");
        assert_eq!(to_yaml("{}", Indentation::TwoSpaces).unwrap(), "{}\n");
        let deep = format!("{}1{}", "[".repeat(11), "]".repeat(11));
        assert_eq!(to_yaml(&deep, Indentation::TwoSpaces), Err(Message::key("InvalidJson")));
        let ok = format!("{}1{}", "[".repeat(10), "]".repeat(10));
        assert!(to_yaml(&ok, Indentation::TwoSpaces).is_ok());
    }

    #[test]
    fn reads_yaml_scalars_like_the_original() {
        let yaml =
            "a: 1.50\nb: 007\nc: True\nd: '12'\ne: ~\nf: 1e3\ng: -3\nh: \"false\"\ni: yes\n1: x\ntrue: y\nj: |\n  42\n";
        assert_eq!(
            to_json(yaml, Indentation::TwoSpaces).unwrap(),
            "{\n  \"a\": 1.50,\n  \"b\": 7,\n  \"c\": true,\n  \"d\": \"12\",\n  \"e\": null,\n  \"f\": \"1e3\",\n  \
             \"g\": -3,\n  \"h\": \"false\",\n  \"i\": \"yes\",\n  \"1\": \"x\",\n  \"True\": \"y\",\n  \"j\": 42\n}"
        );
    }

    #[test]
    fn reads_anchors_and_rejects_scalars_and_streams() {
        assert_eq!(
            to_json("a: &x [1]\nb: *x\n", Indentation::TwoSpaces).unwrap(),
            "{\n  \"a\": [\n    1\n  ],\n  \"b\": [\n    1\n  ]\n}"
        );
        assert_eq!(
            to_json("just text", Indentation::TwoSpaces),
            Err(Message::key("InvalidYaml"))
        );
        assert_eq!(
            to_json("# only a comment", Indentation::TwoSpaces),
            Err(Message::key("InvalidYaml"))
        );
        assert_eq!(
            to_json("a: 1\n---\nb: 2\n", Indentation::TwoSpaces),
            Err(Message::key("InvalidYaml"))
        );
        assert_eq!(to_json("[]", Indentation::TwoSpaces).unwrap(), "[]");
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convert",
            serde_json::json!({"input": "{\"a\": 1}", "conversion": "jsonToYaml", "indentation": "fourSpaces"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "a: 1\n", "error": null}));
        let response = invoke(
            "convert",
            serde_json::json!({"input": " ", "conversion": "yamlToJson", "indentation": "twoSpaces"}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "", "error": {"kind": "key", "key": "InvalidYaml"}})
        );
    }

    #[test]
    fn yaml_scalars_resolve_like_original_resolvers() {
        let json = to_json(
            "a: 1.50\nb: 007\nc: yes\nd: True\ne: ~\nf: 1e3\ng: '5'\nh: -0\ntrue: x\n",
            Indentation::TwoSpaces,
        )
        .unwrap();
        assert_eq!(
            json,
            "{\n  \"a\": 1.50,\n  \"b\": 7,\n  \"c\": \"yes\",\n  \"d\": true,\n  \"e\": null,\n  \
             \"f\": \"1e3\",\n  \"g\": \"5\",\n  \"h\": 0,\n  \"True\": \"x\"\n}"
        );
    }

    #[test]
    fn json_array_nesting_limit_matches_original() {
        let nested = |depth: usize| format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
        assert!(to_yaml(&nested(10), Indentation::TwoSpaces).is_ok());
        assert_eq!(
            to_yaml(&nested(11), Indentation::TwoSpaces),
            Err(Message::key("InvalidJson"))
        );
    }

    #[test]
    fn json_numbers_keep_decimal_digits_and_scale() {
        assert_eq!(
            to_yaml(
                r#"{"a":12345678901234567890123,"b":1.50,"c":1.0}"#,
                Indentation::TwoSpaces
            )
            .unwrap(),
            "a: 12345678901234567890123\nb: 1.50\nc: 1.0\n"
        );
    }

    /// Runs `f` on a thread with the 2 MiB stack that Tauri's blocking tasks get, where a stack
    /// overflow aborts the whole app.
    fn on_small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap()
    }

    #[test]
    fn deep_yaml_is_rejected_instead_of_overflowing_the_stack() {
        let mut deep = String::from("a:\n");
        for level in 1..3000 {
            deep.push_str(&" ".repeat(level));
            deep.push_str("b:\n");
        }
        deep.push_str(&" ".repeat(3000));
        deep.push_str("c: 1\n");
        let result = on_small_stack(move || to_json(&deep, Indentation::TwoSpaces));
        assert_eq!(result, Err(Message::key("InvalidYaml")));

        let flow = format!("a: {}1{}", "[".repeat(5000), "]".repeat(5000));
        let result = on_small_stack(move || to_json(&flow, Indentation::TwoSpaces));
        assert!(result.is_err());

        let sequences = format!("{}1\n", "- ".repeat(3000));
        let result = on_small_stack(move || to_json(&sequences, Indentation::TwoSpaces));
        assert_eq!(result, Err(Message::key("InvalidYaml")));

        let mut allowed = String::new();
        for level in 0..MAX_YAML_DEPTH {
            allowed.push_str(&" ".repeat(level));
            allowed.push_str("b:\n");
        }
        let result = on_small_stack(move || to_json(&allowed, Indentation::TwoSpaces));
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn aliases_cannot_expand_without_bound() {
        let mut laughs = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for level in 1..10 {
            let previous = format!("*a{}", level - 1);
            let items = [previous.as_str(); 10].join(", ");
            laughs.push_str(&format!("a{level}: &a{level} [{items}]\n"));
        }
        assert_eq!(
            to_json(&laughs, Indentation::TwoSpaces),
            Err(Message::key("InvalidYaml"))
        );

        let mut chain = String::from("a0: &a0 [x]\n");
        for level in 1..300 {
            chain.push_str(&format!("a{level}: &a{level} [*a{}]\n", level - 1));
        }
        let result = on_small_stack(move || to_json(&chain, Indentation::TwoSpaces));
        assert_eq!(result, Err(Message::key("InvalidYaml")));

        assert!(to_json("a: *missing", Indentation::TwoSpaces).is_err());
    }

    #[test]
    fn json_deeper_than_newtonsoft_max_depth_is_rejected() {
        let nested = |depth: usize| format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        assert!(to_yaml(&nested(64), Indentation::TwoSpaces).is_ok());
        assert_eq!(
            to_yaml(&nested(65), Indentation::TwoSpaces),
            Err(Message::text("The maximum configured depth of 64 has been exceeded."))
        );
        assert!(to_yaml(&nested(5000), Indentation::TwoSpaces).is_err());
    }
}
