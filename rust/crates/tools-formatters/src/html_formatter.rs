use std::borrow::Cow;
use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use markup_fmt::config::{DoctypeKeywordCase, FormatOptions, LanguageOptions, LayoutOptions};
use markup_fmt::{Hints, Language};
use serde::Deserialize;
use serde_json::Value;

use crate::cli_options::indentation_choices;
use crate::code_format::{FormatResponse, PRINT_WIDTH, layout, write_cli_result};
use crate::css_formatter::{self, StyleLanguage};
use crate::javascript_formatter::{self, ScriptLanguage};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "HtmlFormatter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{f2ef}'),
        strings: "HtmlFormatter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| {
            Ok(FormatResponse::from(format(&r.input, r.indentation)))
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub indentation: Indentation,
}

/// Beautifies with markup_fmt, formatting `<style>` with malva and `<script>` with dprint, or minifies when
/// `indentation` is `Minified`. Blank input gives empty output.
pub fn format(input: &str, indentation: Indentation) -> Result<String, String> {
    if input.trim().is_empty() {
        return Ok(String::new());
    }
    match indentation {
        Indentation::Minified => Ok(minify(input)),
        _ => beautify(input, indentation),
    }
}

pub fn beautify(input: &str, indentation: Indentation) -> Result<String, String> {
    let (indent_width, use_tabs) = layout(indentation);
    let options = FormatOptions {
        layout: LayoutOptions {
            print_width: PRINT_WIDTH,
            use_tabs,
            indent_width,
            ..LayoutOptions::default()
        },
        language: LanguageOptions {
            script_indent: true,
            style_indent: true,
            doctype_keyword_case: DoctypeKeywordCase::Ignore,
            ..LanguageOptions::default()
        },
    };
    let formatted = markup_fmt::format_text(input, Language::Html, &options, |code, hints| {
        Ok(format_embedded(code, &hints, indentation))
    })
    .map_err(|e| e.to_string())?;
    Ok(formatted.trim_end_matches('\n').to_owned())
}

/// Formats the content of a `<style>` or `<script>` element or a `style` attribute. Code that does not parse,
/// and languages this tool does not format, are left as they are.
fn format_embedded<'a>(code: &'a str, hints: &Hints, indentation: Indentation) -> Cow<'a, str> {
    let formatted = match hints.ext {
        "css" => css_formatter::beautify(code, StyleLanguage::Css, indentation),
        "scss" => css_formatter::beautify(code, StyleLanguage::Scss, indentation),
        "less" => css_formatter::beautify(code, StyleLanguage::Less, indentation),
        "js" | "mjs" | "cjs" | "jsx" => javascript_formatter::beautify(code, ScriptLanguage::JavaScript, indentation),
        "ts" | "mts" | "cts" | "tsx" => javascript_formatter::beautify(code, ScriptLanguage::TypeScript, indentation),
        _ => return Cow::Borrowed(code),
    };
    formatted.map_or(Cow::Borrowed(code), Cow::Owned)
}

/// Elements whose surrounding whitespace can render as a space. Whitespace next to any other element
/// (block, table and document-level elements) is removed; next to these it is collapsed to one space.
/// Custom elements count as inline.
const INLINE_ELEMENTS: &[&str] = &[
    "a", "abbr", "acronym", "audio", "b", "bdi", "bdo", "big", "br", "button", "canvas", "cite", "code", "data", "del",
    "dfn", "em", "embed", "font", "i", "iframe", "img", "input", "ins", "kbd", "label", "mark", "math", "meter",
    "nobr", "noscript", "object", "output", "picture", "progress", "q", "rp", "rt", "ruby", "s", "samp", "script",
    "select", "slot", "small", "span", "strike", "strong", "style", "sub", "sup", "svg", "template", "textarea",
    "time", "tt", "u", "var", "video", "wbr",
];

const RAW_TEXT_ELEMENTS: &[&str] = &["script", "style", "textarea", "title", "xmp"];

#[derive(Debug)]
enum Token {
    Text(String),
    StartTag { name: String, markup: String },
    EndTag { name: String, markup: String },
    Other(String),
}

impl Token {
    fn is_whitespace_boundary(&self) -> bool {
        match self {
            Token::StartTag { name, .. } | Token::EndTag { name, .. } => {
                !INLINE_ELEMENTS.contains(&name.as_str()) && !name.contains('-')
            }
            Token::Other(_) => true,
            Token::Text(_) => false,
        }
    }
}

/// Minifies like html-minifier-terser with `collapseWhitespace`, `removeComments`, `minifyCSS` and `minifyJS`:
/// comments other than conditional comments are removed, whitespace runs become one space and disappear next
/// to block-level elements, whitespace inside tags is reduced, and `<style>` and `<script>` content is minified.
/// `<pre>`, `<textarea>` and attribute values are kept as written.
pub fn minify(input: &str) -> String {
    let tokens = tokenize(input);
    let mut out = String::with_capacity(input.len());
    let mut pre_depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Text(text) if pre_depth > 0 => out.push_str(text),
            Token::Text(text) => {
                let mut collapsed = collapse_whitespace(text);
                let at_start = index == 0 || tokens[index - 1].is_whitespace_boundary();
                let at_end = tokens.get(index + 1).is_none_or(Token::is_whitespace_boundary);
                if at_end && collapsed.ends_with(' ') {
                    collapsed.pop();
                }
                if at_start && collapsed.starts_with(' ') {
                    collapsed.remove(0);
                }
                out.push_str(&collapsed);
            }
            Token::StartTag { name, markup } => {
                pre_depth += usize::from(name == "pre");
                out.push_str(markup);
            }
            Token::EndTag { name, markup } => {
                pre_depth = pre_depth.saturating_sub(usize::from(name == "pre"));
                out.push_str(markup);
            }
            Token::Other(markup) => out.push_str(markup),
        }
    }
    out
}

fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if is_html_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

fn is_html_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut text = String::new();
    let mut rest = input;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            text.push_str(rest);
            break;
        };
        text.push_str(&rest[..lt]);
        rest = &rest[lt..];
        let after = &rest[1..];
        if let Some(comment) = after.strip_prefix("!--") {
            let end = comment.find("-->").map_or(rest.len(), |e| 4 + e + 3);
            if comment.starts_with("[if") || comment.starts_with("<![endif]") {
                flush_text(&mut tokens, &mut text);
                tokens.push(Token::Other(rest[..end].to_owned()));
            }
            rest = &rest[end..];
        } else if after.starts_with(['!', '?']) {
            let end = after.find('>').map_or(rest.len(), |e| e + 2);
            flush_text(&mut tokens, &mut text);
            tokens.push(Token::Other(collapse_whitespace(&rest[..end])));
            rest = &rest[end..];
        } else if let Some(end_tag) = after
            .strip_prefix('/')
            .filter(|t| t.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            let name_len = end_tag
                .find(|c: char| is_html_space(c) || c == '>' || c == '/')
                .unwrap_or(end_tag.len());
            let end = after.find('>').map_or(rest.len(), |e| e + 2);
            flush_text(&mut tokens, &mut text);
            tokens.push(Token::EndTag {
                name: end_tag[..name_len].to_ascii_lowercase(),
                markup: format!("</{}>", &end_tag[..name_len]),
            });
            rest = &rest[end..];
        } else if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            flush_text(&mut tokens, &mut text);
            let (tag, consumed) = read_start_tag(rest);
            rest = &rest[consumed..];
            let name = tag.name.to_ascii_lowercase();
            if RAW_TEXT_ELEMENTS.contains(&name.as_str()) && !tag.self_closing {
                let content_end = find_end_tag(rest, &name).unwrap_or(rest.len());
                let content = &rest[..content_end];
                let minified = minify_raw_text(&name, &tag, content);
                tokens.push(Token::StartTag {
                    name: name.clone(),
                    markup: tag.markup,
                });
                if !minified.is_empty() {
                    tokens.push(Token::Other(minified));
                }
                rest = &rest[content_end..];
            } else {
                tokens.push(Token::StartTag {
                    name,
                    markup: tag.markup,
                });
            }
        } else {
            text.push('<');
            rest = after;
        }
    }
    flush_text(&mut tokens, &mut text);
    tokens
}

fn flush_text(tokens: &mut Vec<Token>, text: &mut String) {
    if !text.is_empty() {
        tokens.push(Token::Text(std::mem::take(text)));
    }
}

struct StartTag {
    name: String,
    markup: String,
    self_closing: bool,
    attributes: Vec<(String, Option<String>)>,
}

/// Reads `<name attr=value ...>` at the start of `input`; returns the tag rebuilt with single spaces and the
/// number of bytes read.
fn read_start_tag(input: &str) -> (StartTag, usize) {
    let bytes = input.as_bytes();
    let mut i = 1;
    while i < bytes.len() && !is_html_space(bytes[i] as char) && bytes[i] != b'>' && bytes[i] != b'/' {
        i += 1;
    }
    let name = input[1..i].to_owned();
    let mut markup = format!("<{name}");
    let mut attributes = Vec::new();
    let mut self_closing = false;
    let mut last_value_unquoted = false;
    loop {
        while i < bytes.len() && is_html_space(bytes[i] as char) {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        match bytes[i] {
            b'>' => {
                i += 1;
                break;
            }
            b'/' if bytes.get(i + 1) == Some(&b'>') => {
                self_closing = true;
                if last_value_unquoted {
                    markup.push(' ');
                }
                markup.push('/');
                i += 1;
                continue;
            }
            b'/' => {
                i += 1;
                continue;
            }
            _ => {}
        }
        let start = i;
        while i < bytes.len()
            && !is_html_space(bytes[i] as char)
            && !matches!(bytes[i], b'>' | b'=')
            && !(bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'>'))
        {
            i += 1;
        }
        let attribute = input[start..i].to_owned();
        let mut j = i;
        while j < bytes.len() && is_html_space(bytes[j] as char) {
            j += 1;
        }
        let mut value = None;
        if bytes.get(j) == Some(&b'=') {
            j += 1;
            while j < bytes.len() && is_html_space(bytes[j] as char) {
                j += 1;
            }
            let value_start = j;
            if let Some(&quote) = bytes.get(j).filter(|b| **b == b'"' || **b == b'\'') {
                j = input[j + 1..]
                    .find(quote as char)
                    .map_or(bytes.len(), |e| j + 1 + e + 1);
                last_value_unquoted = false;
            } else {
                while j < bytes.len() && !is_html_space(bytes[j] as char) && bytes[j] != b'>' {
                    j += 1;
                }
                last_value_unquoted = true;
            }
            value = Some(input[value_start..j].to_owned());
            i = j;
        } else {
            last_value_unquoted = false;
        }
        markup.push(' ');
        markup.push_str(&attribute);
        if let Some(value) = &value {
            markup.push('=');
            markup.push_str(value);
        }
        attributes.push((attribute.to_ascii_lowercase(), value));
    }
    markup.push('>');
    (
        StartTag {
            name,
            markup,
            self_closing,
            attributes,
        },
        i.min(input.len()),
    )
}

fn find_end_tag(rest: &str, name: &str) -> Option<usize> {
    let lower = rest.to_ascii_lowercase();
    let needle = format!("</{name}");
    let mut from = 0;
    while let Some(found) = lower[from..].find(&needle) {
        let at = from + found;
        let next = lower.as_bytes().get(at + needle.len());
        if next.is_none_or(|b| is_html_space(*b as char) || *b == b'>' || *b == b'/') {
            return Some(at);
        }
        from = at + needle.len();
    }
    None
}

fn attribute_value<'a>(tag: &'a StartTag, name: &str) -> Option<&'a str> {
    tag.attributes
        .iter()
        .find(|(attribute, _)| attribute == name)
        .and_then(|(_, value)| value.as_deref())
        .map(|value| value.trim_matches(['"', '\'']).trim())
}

fn minify_raw_text(name: &str, tag: &StartTag, content: &str) -> String {
    match name {
        "script" => {
            let script_type = attribute_value(tag, "type").unwrap_or("").to_ascii_lowercase();
            let is_javascript = matches!(
                script_type.as_str(),
                "" | "module" | "text/javascript" | "application/javascript" | "text/ecmascript"
            );
            if !is_javascript || content.trim().is_empty() {
                return content.trim().to_owned();
            }
            javascript_formatter::minify(content, ScriptLanguage::JavaScript)
                .map(|code| code.trim_end_matches(';').to_owned())
                .unwrap_or_else(|_| content.to_owned())
        }
        "style" => {
            let is_css = attribute_value(tag, "type").is_none_or(|t| t.eq_ignore_ascii_case("text/css"));
            if !is_css {
                return content.to_owned();
            }
            match css_formatter::beautify(content, StyleLanguage::Css, Indentation::TwoSpaces) {
                Ok(_) => css_formatter::minify(content, StyleLanguage::Css),
                Err(_) => content.to_owned(),
            }
        }
        "title" => collapse_whitespace(content).trim_matches(' ').to_owned(),
        _ => content.to_owned(),
    }
}

/// Beautify or minify HTML, including the CSS in <style> and the JavaScript in <script>.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The HTML, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces or OneTab to beautify; Minified to minify.
    #[arg(long, value_parser = indentation_choices(), ignore_case = true, default_value = "TwoSpaces")]
    indentation: Indentation,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    write_cli_result(format(&input, args.indentation), args.output_file.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../testdata/web_formatters/", $name))
        };
    }

    #[test]
    fn beautifies_like_prettier() {
        // Expected outputs: prettier 3.10.3 with its defaults, --tab-width 4 and --use-tabs. The embedded
        // <style> and <script> are formatted too.
        let input = fixture!("beautify2.html");
        for (indentation, expected) in [
            (Indentation::TwoSpaces, fixture!("beautify2.html.prettier")),
            (Indentation::FourSpaces, fixture!("beautify2.html.prettier4")),
            (Indentation::OneTab, fixture!("beautify2.html.prettiertab")),
        ] {
            assert_eq!(
                format(input, indentation).unwrap(),
                expected.trim_end(),
                "{indentation:?}"
            );
        }
    }

    #[test]
    fn minifies_like_html_minifier_terser() {
        // Expected output: html-minifier-terser 7.2.0 with collapseWhitespace, removeComments, minifyCSS and
        // minifyJS. <pre> content is kept, the comment is removed, <style> and <script> are minified.
        assert_eq!(
            format(fixture!("minify.html"), Indentation::Minified).unwrap(),
            fixture!("minify.html.hmt")
        );
    }

    #[test]
    fn minifying_collapses_whitespace_inside_tags_and_keeps_attribute_values() {
        assert_eq!(
            minify("<p   class = \"a  b\"\n  hidden >x  <br/>  y</p>"),
            "<p class=\"a  b\" hidden>x <br/> y</p>"
        );
        assert_eq!(minify("<img  src=a.png   />"), "<img src=a.png />");
    }

    #[test]
    fn minifying_keeps_conditional_comments_and_textarea_content() {
        assert_eq!(
            minify("<!--[if IE]><p>old</p><![endif]-->\n<textarea>  a\n b </textarea>"),
            "<!--[if IE]><p>old</p><![endif]--><textarea>  a\n b </textarea>"
        );
    }

    #[test]
    fn reports_syntax_errors() {
        let error = format("<div>\n<p>x</div>", Indentation::TwoSpaces).unwrap_err();
        assert!(error.contains("line 2"), "{error}");
    }
}
