use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cli_options::parse_indentation;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "XmlFormatter",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0122}'),
        strings: "XmlFormatter",
        accepted_data_types: &[data_types::XML],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| Ok(format_request(&r))),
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
    pub new_line_on_attributes: bool,
}

/// `output` is the formatted XML, the parser's error message when `succeeded` is false,
/// or empty for blank input. The original shows all three in the output editor.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
    pub succeeded: bool,
}

pub fn format_request(request: &FormatRequest) -> FormatResponse {
    match format(&request.input, request.indentation, request.new_line_on_attributes) {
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

/// Port of DevToys' `XmlHelper.Format`: loads the document like `XmlDocument.LoadXml` (insignificant
/// whitespace dropped) and writes it like `XmlWriter` with `Indent` and `NewLineOnAttributes`.
/// Blank input is an error with an empty message.
pub fn format(input: &str, indentation: Indentation, new_line_on_attributes: bool) -> Result<String, String> {
    if input.trim().is_empty() {
        return Err(String::new());
    }
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let document = Parser::new(input).parse()?;
    let mut writer = Writer {
        out: String::with_capacity(input.len()),
        unit: (indentation != Indentation::Minified).then(|| indentation.unit()),
        new_line_on_attributes,
        level: 0,
        mixed: false,
        after_text: true,
    };
    if let Some(declaration) = &document.declaration {
        writer.out.push_str(&declaration.render());
        writer.after_text = false;
    }
    for node in &document.nodes {
        writer.node(node);
    }
    Ok(writer.out)
}

struct Document {
    declaration: Option<Declaration>,
    nodes: Vec<Node>,
}

struct Declaration {
    encoding: Option<String>,
    standalone: Option<String>,
}

impl Declaration {
    /// `XmlDocument.Save` starts the document with the writer's own declaration, whose encoding is
    /// the `StringBuilder`'s UTF-16; DevToys then puts back the original encoding or removes it.
    fn render(&self) -> String {
        let standalone = match self.standalone.as_deref() {
            Some(value @ ("yes" | "no")) => format!(" standalone=\"{value}\""),
            _ => String::new(),
        };
        let written = format!("<?xml version=\"1.0\" encoding=\"utf-16\"{standalone}?>");
        match self.encoding.as_deref().filter(|e| !e.is_empty()) {
            Some(encoding) => written.replace("utf-16", encoding),
            None => written.replace("encoding=\"utf-16\"", ""),
        }
    }
}

/// Text and attribute values are stored escaped, ready to be written.
enum Node {
    Element {
        name: String,
        attributes: Vec<(String, String)>,
        children: Vec<Node>,
        self_closing: bool,
    },
    Text(String),
    CData(String),
    Comment(String),
    Instruction(String),
    DocType(String),
}

struct Writer {
    out: String,
    unit: Option<&'static str>,
    new_line_on_attributes: bool,
    level: usize,
    mixed: bool,
    after_text: bool,
}

impl Writer {
    fn indent(&mut self) {
        if let Some(unit) = self.unit {
            self.out.push('\n');
            self.out.push_str(&unit.repeat(self.level));
        }
    }

    fn indent_before_markup(&mut self) {
        if !self.mixed && !self.after_text {
            self.indent();
        }
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Element {
                name,
                attributes,
                children,
                self_closing,
            } => self.element(name, attributes, children, *self_closing),
            Node::Text(text) => {
                self.mixed = true;
                self.out.push_str(text);
                self.after_text = true;
            }
            Node::CData(text) => {
                self.mixed = true;
                self.out.push_str(&format!("<![CDATA[{text}]]>"));
                self.after_text = false;
            }
            Node::Comment(text) => self.markup(&format!("<!--{text}-->")),
            Node::Instruction(text) => self.markup(&format!("<?{text}?>")),
            Node::DocType(text) => self.markup(&format!("<!DOCTYPE {text}>")),
        }
    }

    fn markup(&mut self, text: &str) {
        self.indent_before_markup();
        self.out.push_str(text);
        self.after_text = false;
    }

    fn element(&mut self, name: &str, attributes: &[(String, String)], children: &[Node], self_closing: bool) {
        self.indent_before_markup();
        self.out.push('<');
        self.out.push_str(name);
        self.level += 1;
        let parent_mixed = self.mixed;
        for (key, value) in attributes {
            if self.new_line_on_attributes && self.unit.is_some() {
                self.indent();
            } else {
                self.out.push(' ');
            }
            self.out.push_str(&format!("{key}=\"{value}\""));
        }
        self.after_text = false;
        if children.is_empty() {
            self.out.push_str(if self_closing { " />" } else { "></" });
            if !self_closing {
                self.out.push_str(name);
                self.out.push('>');
            }
        } else {
            self.out.push('>');
            for child in children {
                self.node(child);
            }
            self.level -= 1;
            self.indent_before_markup();
            self.level += 1;
            self.out.push_str(&format!("</{name}>"));
        }
        self.level -= 1;
        self.mixed = parent_mixed;
        self.after_text = false;
    }
}

fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            c => out.push(c),
        }
    }
}

fn escape_attribute(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
}

fn predefined_entity(name: &str) -> Option<char> {
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "apos" => Some('\''),
        "quot" => Some('"'),
        _ => None,
    }
}

fn is_xml_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// XmlException.BuildCharExceptionArgs shows NUL as `.`.
fn invalid_character(c: char) -> String {
    let shown = if c == '\0' { ".".to_owned() } else { c.to_string() };
    format!(
        "'{shown}', hexadecimal value 0x{:02X}, is an invalid character.",
        c as u32
    )
}

fn char_reference(name: &str) -> Option<char> {
    let number = name.strip_prefix('#')?;
    let code = match number.strip_prefix('x') {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => number.parse().ok()?,
    };
    char::from_u32(code)
}

struct OpenElement {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
    prefixes: Vec<String>,
    preserve_space: bool,
    line: usize,
    column: usize,
}

struct PendingText {
    escaped: String,
    first_non_whitespace: Option<usize>,
}

struct Parser<'a> {
    input: &'a str,
    line_starts: Vec<usize>,
    stack: Vec<OpenElement>,
    nodes: Vec<Node>,
    declaration: Option<Declaration>,
    root_seen: bool,
    has_doctype: bool,
    events_seen: bool,
    text: Option<PendingText>,
}

/// libxml2's default limit. The DOM is written and dropped recursively, so an unbounded depth would abort the app
/// with a stack overflow; XmlDocument has no limit and fails the same way only much deeper.
const MAX_DEPTH: usize = 256;

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        let line_starts = std::iter::once(0)
            .chain(input.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Parser {
            input,
            line_starts,
            stack: Vec::new(),
            nodes: Vec::new(),
            declaration: None,
            root_seen: false,
            has_doctype: false,
            events_seen: false,
            text: None,
        }
    }

    fn location(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.input.len());
        let line = self.line_starts.partition_point(|&start| start <= offset);
        let line_start = self.line_starts[line - 1];
        let column = self.input[line_start..offset].chars().count() + 1;
        (line, column)
    }

    fn error_at(&self, message: &str, offset: usize) -> String {
        let (line, column) = self.location(offset);
        format!("{message} Line {line}, position {column}.")
    }

    fn parse(mut self) -> Result<Document, String> {
        let mut reader = Reader::from_str(self.input);
        let config = reader.config_mut();
        config.check_end_names = false;
        config.check_comments = true;
        loop {
            let start = reader.buffer_position() as usize;
            let event = reader.read_event().map_err(|e| {
                let message = e.to_string();
                self.error_at(&message, reader.error_position() as usize)
            })?;
            match event {
                Event::Text(text) => {
                    self.check_character_data(start, start + text.len())?;
                    self.add_text(&text.xml10_content(), start);
                }
                Event::GeneralRef(reference) => self.add_reference(&reference, start)?,
                Event::Eof => {
                    self.flush_text()?;
                    return self.finish();
                }
                event => {
                    self.flush_text()?;
                    self.markup(event, start)?;
                }
            }
            self.events_seen = true;
        }
    }

    /// XmlTextReader rejects `]]>` and characters outside the XML Char production in text.
    fn check_character_data(&self, start: usize, end: usize) -> Result<(), String> {
        let raw = &self.input[start..end];
        if let Some(at) = raw.find("]]>") {
            return Err(self.error_at("']]>' is not allowed in character data.", start + at));
        }
        match raw.char_indices().find(|&(_, c)| !is_xml_char(c)) {
            Some((at, c)) => Err(self.error_at(&invalid_character(c), start + at)),
            None => Ok(()),
        }
    }

    fn add_text(&mut self, text: &str, start: usize) {
        let pending = self.text.get_or_insert(PendingText {
            escaped: String::new(),
            first_non_whitespace: None,
        });
        if pending.first_non_whitespace.is_none() {
            pending.first_non_whitespace = text.find(|c: char| !is_xml_whitespace(c)).map(|i| start + i);
        }
        escape_text(text, &mut pending.escaped);
    }

    fn add_reference(&mut self, reference: &BytesRef, start: usize) -> Result<(), String> {
        let name = reference.xml10_content();
        let resolved = predefined_entity(&name).or_else(|| char_reference(&name));
        if let Some(c) = resolved
            && !is_xml_char(c)
        {
            let digits = if name.starts_with("#x") { 3 } else { 2 };
            return Err(self.error_at(&invalid_character(c), start + digits));
        }
        let pending = self.text.get_or_insert(PendingText {
            escaped: String::new(),
            first_non_whitespace: None,
        });
        match resolved {
            Some(c) => {
                if !is_xml_whitespace(c) && pending.first_non_whitespace.is_none() {
                    pending.first_non_whitespace = Some(start);
                }
                escape_text(&c.to_string(), &mut pending.escaped);
            }
            None if self.has_doctype => {
                pending.first_non_whitespace.get_or_insert(start);
                pending.escaped.push_str(&format!("&{name};"));
            }
            None => {
                return Err(self.error_at(&format!("Reference to undeclared entity '{name}'."), start + 1));
            }
        }
        Ok(())
    }

    fn flush_text(&mut self) -> Result<(), String> {
        let Some(text) = self.text.take() else {
            return Ok(());
        };
        let Some(first) = text.first_non_whitespace else {
            // XmlDocument drops whitespace-only text unless xml:space="preserve" makes it significant.
            if let Some(parent) = self.stack.last_mut()
                && parent.preserve_space
            {
                parent.children.push(Node::Text(text.escaped));
            }
            return Ok(());
        };
        match self.stack.last_mut() {
            Some(parent) => {
                parent.children.push(Node::Text(text.escaped));
                Ok(())
            }
            None => Err(self.error_at("Data at the root level is invalid.", first)),
        }
    }

    fn push(&mut self, node: Node) {
        match self.stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => self.nodes.push(node),
        }
    }

    fn markup(&mut self, event: Event, start: usize) -> Result<(), String> {
        match event {
            Event::Decl(declaration) => {
                if start != 0 || self.events_seen {
                    return Err(self.error_at(
                        "Unexpected XML declaration. The XML declaration must be the first node in the document, and no white space characters are allowed to appear before it.",
                        start + 2,
                    ));
                }
                let attribute = |value: Option<Result<std::borrow::Cow<str>, _>>| {
                    value.and_then(Result::ok).map(|v| v.into_owned())
                };
                self.declaration = Some(Declaration {
                    encoding: attribute(declaration.encoding()),
                    standalone: attribute(declaration.standalone()),
                });
            }
            Event::Start(element) => {
                if self.stack.len() == MAX_DEPTH {
                    return Err(self.error_at(
                        &format!("The document exceeds the maximum element depth of {MAX_DEPTH}."),
                        start + 1,
                    ));
                }
                let open = self.open_element(&element, start)?;
                self.stack.push(open);
            }
            Event::Empty(element) => {
                let open = self.open_element(&element, start)?;
                self.push(Node::Element {
                    name: open.name,
                    attributes: open.attributes,
                    children: Vec::new(),
                    self_closing: true,
                });
            }
            Event::End(end) => {
                let name = end.name().0.to_owned();
                let Some(open) = self.stack.pop() else {
                    return Err(self.error_at("Unexpected end tag.", start + 2));
                };
                if open.name != name {
                    return Err(self.error_at(
                        &format!(
                            "The '{}' start tag on line {} position {} does not match the end tag of '{name}'.",
                            open.name, open.line, open.column
                        ),
                        start + 2,
                    ));
                }
                self.push(Node::Element {
                    name: open.name,
                    attributes: open.attributes,
                    children: open.children,
                    self_closing: false,
                });
            }
            Event::CData(data) => {
                if self.stack.is_empty() {
                    return Err(self.error_at("Data at the root level is invalid.", start));
                }
                self.push(Node::CData(data.xml10_content().into_owned()));
            }
            Event::Comment(comment) => self.push(Node::Comment(comment.xml10_content().into_owned())),
            Event::PI(instruction) => {
                let target = instruction.target();
                let data = instruction.content().trim_start();
                let text = if data.is_empty() {
                    target.to_owned()
                } else {
                    format!("{target} {data}")
                };
                self.push(Node::Instruction(text));
            }
            Event::DocType(doctype) => {
                self.has_doctype = true;
                self.push(Node::DocType(doctype.xml10_content().trim().to_owned()));
            }
            Event::Text(_) | Event::GeneralRef(_) | Event::Eof => {}
        }
        Ok(())
    }

    fn open_element(&mut self, element: &BytesStart, start: usize) -> Result<OpenElement, String> {
        let name_offset = start + 1;
        if self.stack.is_empty() {
            if self.root_seen {
                return Err(self.error_at("There are multiple root elements.", name_offset));
            }
            self.root_seen = true;
        }
        let name = element.name().0.to_owned();
        let mut attributes: Vec<(String, String)> = Vec::new();
        let mut prefixes = Vec::new();
        for attribute in element.attributes().with_checks(false) {
            let attribute = attribute.map_err(|e| self.error_at(&e.to_string(), name_offset))?;
            let key = attribute.key.0.to_owned();
            if attributes.iter().any(|(existing, _)| *existing == key) {
                return Err(self.error_at(&format!("'{key}' is a duplicate attribute name."), name_offset));
            }
            if let Some(prefix) = key.strip_prefix("xmlns:") {
                prefixes.push(prefix.to_owned());
            }
            let value = self.attribute_value(&attribute.value, name_offset)?;
            attributes.push((key, value));
        }

        let declared = |prefix: &str| {
            prefix == "xml"
                || prefix == "xmlns"
                || prefixes.iter().any(|p| p == prefix)
                || self.stack.iter().any(|e| e.prefixes.iter().any(|p| p == prefix))
        };
        let names = std::iter::once(name.as_str()).chain(attributes.iter().map(|(key, _)| key.as_str()));
        for qualified in names {
            if let Some((prefix, _)) = qualified.split_once(':')
                && !declared(prefix)
            {
                return Err(self.error_at(&format!("'{prefix}' is an undeclared prefix."), name_offset));
            }
        }

        let preserve_space = match attributes.iter().find(|(key, _)| key == "xml:space") {
            Some((_, value)) => value == "preserve",
            None => self.stack.last().is_some_and(|parent| parent.preserve_space),
        };
        let (line, column) = self.location(name_offset);
        Ok(OpenElement {
            name,
            attributes,
            children: Vec::new(),
            prefixes,
            preserve_space,
            line,
            column,
        })
    }

    /// Attribute-value normalization of XML 1.0: literal tabs and line breaks become spaces,
    /// references are resolved.
    fn attribute_value(&self, raw: &str, offset: usize) -> Result<String, String> {
        let normalized = raw.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ");
        let mut out = String::with_capacity(normalized.len());
        let mut rest = normalized.as_str();
        while let Some(amp) = rest.find('&') {
            escape_attribute(&rest[..amp], &mut out);
            let after = &rest[amp + 1..];
            let Some(semicolon) = after.find(';') else {
                return Err(self.error_at("An error occurred while parsing EntityName.", offset));
            };
            let name = &after[..semicolon];
            match predefined_entity(name).or_else(|| char_reference(name)) {
                Some(c) => escape_attribute(&c.to_string(), &mut out),
                None if self.has_doctype => out.push_str(&format!("&{name};")),
                None => {
                    return Err(self.error_at(&format!("Reference to undeclared entity '{name}'."), offset));
                }
            }
            rest = &after[semicolon + 1..];
        }
        escape_attribute(rest, &mut out);
        Ok(out)
    }

    fn finish(self) -> Result<Document, String> {
        if !self.stack.is_empty() {
            let names: Vec<&str> = self.stack.iter().rev().map(|e| e.name.as_str()).collect();
            return Err(self.error_at(
                &format!(
                    "Unexpected end of file has occurred. The following elements are not closed: {}.",
                    names.join(", ")
                ),
                self.input.len(),
            ));
        }
        if !self.root_seen {
            return Err("Root element is missing.".to_owned());
        }
        Ok(Document {
            declaration: self.declaration,
            nodes: self.nodes,
        })
    }
}

/// Indent or minify an XML document.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The XML text, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces, OneTab or Minified.
    #[arg(long, value_parser = parse_indentation, default_value = "TwoSpaces")]
    indentation: Indentation,
    /// Put each attribute on its own line.
    #[arg(
        long = "newLineOnAttributes",
        num_args = 0..=1,
        default_value_t = false,
        default_missing_value = "true",
        action = clap::ArgAction::Set
    )]
    new_line_on_attributes: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    match format(&input, args.indentation, args.new_line_on_attributes) {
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
    use clap::Parser as _;

    use super::*;

    const INVALID: &str = "<root><xml></root > ";
    const INVALID_MESSAGE: &str =
        "The 'xml' start tag on line 1 position 8 does not match the end tag of 'root'. Line 1, position 14.";

    fn ok(text: &str) -> Result<String, String> {
        Ok(text.replace("\r\n", "\n"))
    }

    fn data(name: &str) -> String {
        let path = format!("{}/testdata/xml_formatter/{name}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned()
    }

    fn helper_cases(indentation: Indentation, cases: &[(&str, &str, bool)]) {
        assert_eq!(format("", indentation, false), Err(String::new()));
        assert_eq!(format(" ", indentation, false), Err(String::new()));
        for (input, expected, new_line) in cases {
            assert_eq!(format(input, indentation, *new_line), ok(expected), "{input:?}");
        }
    }

    #[test]
    fn helper_two_spaces() {
        helper_cases(
            Indentation::TwoSpaces,
            &[
                ("<xml />", "<xml />", false),
                ("<root><xml /></root>", "<root>\r\n  <xml />\r\n</root>", false),
                (
                    "<root><xml test=\"true\" /></root>",
                    "<root>\r\n  <xml test=\"true\" />\r\n</root>",
                    false,
                ),
                (
                    "<root><xml test=\"true\" /></root>",
                    "<root>\r\n  <xml\r\n    test=\"true\" />\r\n</root>",
                    true,
                ),
            ],
        );
    }

    #[test]
    fn helper_four_spaces() {
        helper_cases(
            Indentation::FourSpaces,
            &[
                ("<xml />", "<xml />", false),
                ("<root><xml /></root>", "<root>\r\n    <xml />\r\n</root>", false),
                (
                    "<root><xml test=\"true\" /></root>",
                    "<root>\r\n    <xml test=\"true\" />\r\n</root>",
                    false,
                ),
                (
                    "<root><xml test=\"true\" /></root>",
                    "<root>\r\n    <xml\r\n        test=\"true\" />\r\n</root>",
                    true,
                ),
            ],
        );
    }

    #[test]
    fn helper_one_tab() {
        helper_cases(
            Indentation::OneTab,
            &[
                ("<xml />", "<xml />", false),
                ("<root><xml /></root>", "<root>\r\n\t<xml />\r\n</root>", false),
                (
                    "<root><xml test=\"true\" /></root>",
                    "<root>\r\n\t<xml test=\"true\" />\r\n</root>",
                    false,
                ),
                (
                    "<root><xml test=\"true\" /></root>",
                    "<root>\r\n\t<xml\r\n\t\ttest=\"true\" />\r\n</root>",
                    true,
                ),
            ],
        );
    }

    #[test]
    fn helper_minified() {
        helper_cases(
            Indentation::Minified,
            &[
                ("<xml />", "<xml />", false),
                ("<root>\r\n    <xml />\r\n</root>", "<root><xml /></root>", false),
                ("<root>\r\n      <xml />\r\n</root>", "<root><xml /></root>", false),
                (
                    "<root>\r\n    <xml test=\"true\" />\r\n</root>",
                    "<root><xml test=\"true\" /></root>",
                    false,
                ),
                (
                    "<root>\r\n    <xml\r\n        test=\"true\" />\r\n</root>",
                    "<root><xml test=\"true\" /></root>",
                    true,
                ),
                ("<root>\r\n\t<xml />\r\n</root>", "<root><xml /></root>", false),
                (
                    "<root>\r\n\t<xml test=\"true\" />\r\n</root>",
                    "<root><xml test=\"true\" /></root>",
                    false,
                ),
                (
                    "<root>\r\n\t<xml\r\n\t\ttest=\"true\" />\r\n</root>",
                    "<root><xml test=\"true\" /></root>",
                    true,
                ),
            ],
        );
    }

    #[test]
    fn helper_check_encoding() {
        for (input, expected) in [
            (
                "<?xml version=\"1.0\" ?><Document version=\"0.1\"><Element /></Document>",
                "<?xml version=\"1.0\" ?><Document version=\"0.1\"><Element /></Document>",
            ),
            (
                "<?xml version=\"1.0\" encoding=\"utf-8\"?><Document version=\"0.1\"><Element /></Document>",
                "<?xml version=\"1.0\" encoding=\"utf-8\"?><Document version=\"0.1\"><Element /></Document>",
            ),
            (
                "<?xml version=\"1.0\" encoding=\"utf-16\"?><Document version=\"0.1\"><Element /></Document>",
                "<?xml version=\"1.0\" encoding=\"utf-16\"?><Document version=\"0.1\"><Element /></Document>",
            ),
            (
                "<?xml version=\"1.0\" encoding=\"test\"?><Document version=\"0.1\"><Element /></Document>",
                "<?xml version=\"1.0\" encoding=\"test\"?><Document version=\"0.1\"><Element /></Document>",
            ),
            (
                "<Document version=\"0.1\"><Element /></Document>",
                "<Document version=\"0.1\"><Element /></Document>",
            ),
        ] {
            assert_eq!(format(input, Indentation::Minified, false), ok(expected), "{input}");
        }
        assert_eq!(format("", Indentation::Minified, false), Err(String::new()));
    }

    #[test]
    fn gui_blank_input_gives_empty_output() {
        for input in ["", " "] {
            let response = format_request(&FormatRequest {
                input: input.into(),
                indentation: Indentation::TwoSpaces,
                new_line_on_attributes: false,
            });
            assert_eq!(response.output, "");
        }
    }

    #[test]
    fn gui_and_cli_invalid_xml_gives_exception_message() {
        let response = format_request(&FormatRequest {
            input: INVALID.into(),
            indentation: Indentation::TwoSpaces,
            new_line_on_attributes: false,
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
    fn gui_formats_with_each_indentation_and_new_line_on_attributes() {
        for (input, indentation, new_line, expected) in [
            (
                "<root><xml /></root>",
                Indentation::TwoSpaces,
                false,
                "<root>\r\n  <xml />\r\n</root>",
            ),
            (
                "<root><xml /></root>",
                Indentation::FourSpaces,
                false,
                "<root>\r\n    <xml />\r\n</root>",
            ),
            (
                "<root><xml /></root>",
                Indentation::OneTab,
                false,
                "<root>\r\n\t<xml />\r\n</root>",
            ),
            (
                "<root>\r\n    <xml />\r\n</root>",
                Indentation::Minified,
                false,
                "<root><xml /></root>",
            ),
            (
                "<root><xml test=\"true\" /></root>",
                Indentation::TwoSpaces,
                true,
                "<root>\r\n  <xml\r\n    test=\"true\" />\r\n</root>",
            ),
            (
                "<root><xml test=\"true\" /></root>",
                Indentation::TwoSpaces,
                false,
                "<root>\r\n  <xml test=\"true\" />\r\n</root>",
            ),
        ] {
            let response = format_request(&FormatRequest {
                input: input.into(),
                indentation,
                new_line_on_attributes: new_line,
            });
            assert_eq!(response.output, expected.replace("\r\n", "\n"), "{indentation:?}");
        }
    }

    #[test]
    fn cli_formats_each_indentation() {
        let input = "<root><xml test=\"true\" /></root>";
        for (indentation, new_line, expected) in [
            (
                Indentation::TwoSpaces,
                true,
                "<root>\r\n  <xml\r\n    test=\"true\" />\r\n</root>",
            ),
            (
                Indentation::TwoSpaces,
                false,
                "<root>\r\n  <xml test=\"true\" />\r\n</root>",
            ),
            (
                Indentation::FourSpaces,
                true,
                "<root>\r\n    <xml\r\n        test=\"true\" />\r\n</root>",
            ),
            (
                Indentation::FourSpaces,
                false,
                "<root>\r\n    <xml test=\"true\" />\r\n</root>",
            ),
            (
                Indentation::OneTab,
                true,
                "<root>\r\n\t<xml\r\n\t\ttest=\"true\" />\r\n</root>",
            ),
            (
                Indentation::OneTab,
                false,
                "<root>\r\n\t<xml test=\"true\" />\r\n</root>",
            ),
            (Indentation::Minified, true, "<root><xml test=\"true\" /></root>"),
            (Indentation::Minified, false, "<root><xml test=\"true\" /></root>"),
        ] {
            assert_eq!(
                format(input, indentation, new_line),
                ok(expected),
                "{indentation:?} {new_line}"
            );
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

    fn cli(argv: &[&str]) -> Args {
        Cli::parse_from(std::iter::once("x").chain(argv.iter().copied())).args
    }

    #[test]
    fn cli_invalid_input_returns_error_exit_code() {
        for input in ["", " "] {
            assert_eq!(run(cli(&["--input", input])).unwrap(), -1);
        }
    }

    #[test]
    fn cli_file_input_matches_expected_files() {
        let dir = std::env::temp_dir().join(format!("devtoys-xml-formatter-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = format!("{}/testdata/xml_formatter/ValidXml.xml", env!("CARGO_MANIFEST_DIR"));
        for (expected, options) in [
            ("TwoSpaces.xml", &[][..]),
            ("FourSpaces.xml", &["--indentation", "FourSpaces"][..]),
            ("OneTab.xml", &["--indentation", "OneTab"][..]),
            ("Minified.xml", &["--indentation", "Minified"][..]),
            ("NewLineOnAttributes.xml", &["--newLineOnAttributes"][..]),
        ] {
            let output = dir.join(expected);
            let mut argv = vec!["-i", input.as_str(), "-o", output.to_str().unwrap()];
            argv.extend_from_slice(options);
            assert_eq!(run(cli(&argv)).unwrap(), 0);
            assert_eq!(std::fs::read_to_string(&output).unwrap(), data(expected), "{expected}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nesting_is_limited_instead_of_overflowing_the_stack() {
        let nested = |depth: usize| format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
        assert!(format(&nested(256), Indentation::TwoSpaces, false).is_ok());
        assert_eq!(
            format(&nested(100_000), Indentation::Minified, false),
            Err("The document exceeds the maximum element depth of 256. Line 1, position 770.".to_owned())
        );
    }

    #[test]
    fn mixed_content_is_not_indented() {
        assert_eq!(
            format(
                "<a><b>text<c>x</c> more</b><d><e/></d></a>",
                Indentation::TwoSpaces,
                false
            ),
            ok("<a>\n  <b>text<c>x</c> more</b>\n  <d>\n    <e />\n  </d>\n</a>")
        );
    }

    #[test]
    fn keeps_comments_cdata_instructions_and_empty_elements() {
        assert_eq!(
            format(
                "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><!-- top --><a><!--c--><?pi  data?><b></b><c><![CDATA[<x>]]></c></a>",
                Indentation::TwoSpaces,
                false
            ),
            ok(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<!-- top -->\n<a>\n  <!--c-->\n  <?pi data?>\n  <b></b>\n  <c><![CDATA[<x>]]></c>\n</a>"
            )
        );
    }

    #[test]
    fn escapes_text_and_attributes() {
        assert_eq!(
            format(
                "<a t='x \"y\" &amp; &#x41;&#9;'>1 &lt; 2 &gt; 0 &amp; &#65;</a>",
                Indentation::Minified,
                false
            ),
            ok("<a t=\"x &quot;y&quot; &amp; A&#x9;\">1 &lt; 2 &gt; 0 &amp; A</a>")
        );
    }

    #[test]
    fn reports_well_formedness_errors() {
        for (input, expected) in [
            ("<a/><b/>", "There are multiple root elements. Line 1, position 6."),
            ("text<a/>", "Data at the root level is invalid. Line 1, position 1."),
            (
                "<a><b>",
                "Unexpected end of file has occurred. The following elements are not closed: b, a. Line 1, position 7.",
            ),
            (
                "<a x='1' x='2'/>",
                "'x' is a duplicate attribute name. Line 1, position 2.",
            ),
            ("<p:a/>", "'p' is an undeclared prefix. Line 1, position 2."),
            (
                "<a>&nbsp;</a>",
                "Reference to undeclared entity 'nbsp'. Line 1, position 5.",
            ),
            (
                " <?xml version=\"1.0\"?><a/>",
                "Unexpected XML declaration. The XML declaration must be the first node in the document, and no white space characters are allowed to appear before it. Line 1, position 4.",
            ),
        ] {
            assert_eq!(
                format(input, Indentation::TwoSpaces, false),
                Err(expected.into()),
                "{input}"
            );
        }
        assert!(format("<a", Indentation::TwoSpaces, false).is_err());
    }

    #[test]
    fn namespaced_documents_format() {
        assert_eq!(
            format(
                "<p:a xmlns:p='urn:p'><p:b p:c='1'/></p:a>",
                Indentation::TwoSpaces,
                false
            ),
            ok("<p:a xmlns:p=\"urn:p\">\n  <p:b p:c=\"1\" />\n</p:a>")
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "<a><b/></a>", "indentation": "fourSpaces", "newLineOnAttributes": false}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "<a>\n    <b />\n</a>", "succeeded": true})
        );
    }

    #[test]
    fn minified_keeps_declaration_and_comments_on_one_line() {
        assert_eq!(
            format(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!-- c --><a> <b>t</b> </a>",
                Indentation::Minified,
                false
            ),
            ok("<?xml version=\"1.0\" encoding=\"UTF-8\"?><!-- c --><a><b>t</b></a>")
        );
        assert_eq!(
            format(
                "<?xml version=\"1.0\" standalone=\"yes\"?><a/>",
                Indentation::TwoSpaces,
                false
            ),
            ok("<?xml version=\"1.0\"  standalone=\"yes\"?>\n<a />")
        );
    }

    #[test]
    fn xml_space_preserve_keeps_whitespace() {
        assert_eq!(
            format(
                "<a xml:space=\"preserve\"><b> x </b>  <c/><d xml:space=\"default\"> <e/></d></a>",
                Indentation::TwoSpaces,
                false
            ),
            ok("<a xml:space=\"preserve\">\n  <b> x </b>  <c /><d xml:space=\"default\"><e /></d></a>")
        );
        assert_eq!(
            format("<a xml:space=\"preserve\">  <b/></a>", Indentation::Minified, false),
            ok("<a xml:space=\"preserve\">  <b /></a>")
        );
        assert_eq!(
            format("<a>\u{a0}<b/></a>", Indentation::TwoSpaces, false),
            ok("<a>\u{a0}<b /></a>")
        );
    }

    #[test]
    fn rejects_what_xml_document_rejects() {
        let error = |input: &str| format(input, Indentation::TwoSpaces, false).unwrap_err();
        assert_eq!(
            error("<a>]]></a>"),
            "']]>' is not allowed in character data. Line 1, position 4."
        );
        assert_eq!(
            error("<a>&#0;</a>"),
            "'.', hexadecimal value 0x00, is an invalid character. Line 1, position 6."
        );
        assert_eq!(
            error("<a>&#x1;</a>"),
            "'\u{1}', hexadecimal value 0x01, is an invalid character. Line 1, position 7."
        );
        assert_eq!(
            error("<a>x\u{1}</a>"),
            "'\u{1}', hexadecimal value 0x01, is an invalid character. Line 1, position 5."
        );
    }
}
