use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use malva::Syntax;
use malva::config::{BlockSelectorLineBreak, FormatOptions, LanguageOptions, LayoutOptions};
use serde::Deserialize;
use serde_json::Value;

use crate::cli_options::indentation_choices;
use crate::code_format::{FormatResponse, PRINT_WIDTH, layout, write_cli_result};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "CssFormatter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{e4f5}'),
        strings: "CssFormatter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| {
            Ok(FormatResponse::from(format(&r.input, r.language, r.indentation)))
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
#[value(rename_all = "lower")]
pub enum StyleLanguage {
    /// CSS.
    #[default]
    Css,
    /// SCSS, the brace syntax of Sass.
    Scss,
    /// Less.
    Less,
}

impl StyleLanguage {
    fn syntax(self) -> Syntax {
        match self {
            StyleLanguage::Css => Syntax::Css,
            StyleLanguage::Scss => Syntax::Scss,
            StyleLanguage::Less => Syntax::Less,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub language: StyleLanguage,
    #[serde(default)]
    pub indentation: Indentation,
}

/// Beautifies with malva, or minifies when `indentation` is `Minified`. Blank input gives empty output.
pub fn format(input: &str, language: StyleLanguage, indentation: Indentation) -> Result<String, String> {
    if input.trim().is_empty() {
        return Ok(String::new());
    }
    match indentation {
        Indentation::Minified => {
            beautify(input, language, Indentation::TwoSpaces)?;
            Ok(minify(input, language))
        }
        _ => beautify(input, language, indentation),
    }
}

pub fn beautify(input: &str, language: StyleLanguage, indentation: Indentation) -> Result<String, String> {
    let (indent_width, use_tabs) = layout(indentation);
    let options = FormatOptions {
        layout: LayoutOptions {
            print_width: PRINT_WIDTH,
            use_tabs,
            indent_width,
            ..LayoutOptions::default()
        },
        language: LanguageOptions {
            block_selector_linebreak: BlockSelectorLineBreak::Always,
            ..LanguageOptions::default()
        },
    };
    let formatted = malva::format_text(input, language.syntax(), &options).map_err(|e| e.to_string())?;
    Ok(formatted.trim_end_matches('\n').to_owned())
}

/// Removes comments (except `/*! ... */` licence comments) and the whitespace CSS does not need, like clean-css
/// with optimizations turned off. Strings and `url(...)` are copied unchanged; values are not rewritten.
/// The input is expected to be valid, which `format` checks by parsing it first.
pub fn minify(input: &str, language: StyleLanguage) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut pending_space = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            pending_space = true;
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let end = find_comment_end(&chars, i + 2);
            if chars.get(i + 2) == Some(&'!') {
                push_token(&mut out, &mut pending_space, &chars[i..end]);
            } else {
                pending_space = pending_space || out.ends_with(|c: char| c.is_alphanumeric());
            }
            i = end;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') && language != StyleLanguage::Css {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            pending_space = true;
            continue;
        }
        let end = match c {
            '"' | '\'' => find_string_end(&chars, i),
            _ if starts_with_url(&chars, i) => find_url_end(&chars, i),
            _ => i + 1,
        };
        if c == '}' && out.ends_with(';') {
            out.pop();
        }
        if c == ':' && pending_space && is_declaration_colon(&chars, i) {
            pending_space = false;
        }
        push_token(&mut out, &mut pending_space, &chars[i..end]);
        i = end;
    }
    out
}

const NO_SPACE_AFTER: &[char] = &['{', '}', ';', ',', '(', ':', '>'];
const NO_SPACE_BEFORE: &[char] = &['{', '}', ';', ',', ')', '>', '!'];

fn push_token(out: &mut String, pending_space: &mut bool, token: &[char]) {
    if *pending_space
        && let Some(previous) = out.chars().last()
        && !NO_SPACE_AFTER.contains(&previous)
        && !NO_SPACE_BEFORE.contains(&token[0])
        && !out.ends_with("*/")
    {
        out.push(' ');
    }
    *pending_space = false;
    out.extend(token);
}

/// A colon followed by `;` or `}` before any `{` separates a property from its value; one followed by `{`
/// starts a pseudo-class in a selector, where a space before it is a descendant combinator.
fn is_declaration_colon(chars: &[char], colon: usize) -> bool {
    let mut j = colon + 1;
    while j < chars.len() {
        match chars[j] {
            '"' | '\'' => j = find_string_end(chars, j),
            '{' => return false,
            ';' | '}' => return true,
            _ => j += 1,
        }
    }
    true
}

fn find_comment_end(chars: &[char], from: usize) -> usize {
    (from..chars.len().saturating_sub(1))
        .find(|&j| chars[j] == '*' && chars[j + 1] == '/')
        .map_or(chars.len(), |j| j + 2)
}

fn find_string_end(chars: &[char], start: usize) -> usize {
    let quote = chars[start];
    let mut j = start + 1;
    while j < chars.len() {
        match chars[j] {
            '\\' => j += 2,
            c if c == quote || c == '\n' => return j + 1,
            _ => j += 1,
        }
    }
    chars.len()
}

fn starts_with_url(chars: &[char], i: usize) -> bool {
    let word: String = chars[i..chars.len().min(i + 4)].iter().collect();
    word.eq_ignore_ascii_case("url(") && (i == 0 || !is_name_char(chars[i - 1]))
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

fn find_url_end(chars: &[char], start: usize) -> usize {
    let mut j = start + 4;
    while j < chars.len() {
        match chars[j] {
            '"' | '\'' => j = find_string_end(chars, j),
            '\\' => j += 2,
            ')' => return j + 1,
            _ => j += 1,
        }
    }
    chars.len()
}

/// Beautify or minify CSS, SCSS and Less stylesheets.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The stylesheet, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces or OneTab to beautify; Minified to minify.
    #[arg(long, value_parser = indentation_choices(), ignore_case = true, default_value = "TwoSpaces")]
    indentation: Indentation,
    /// Language of the stylesheet.
    #[arg(long, value_enum, ignore_case = true, default_value_t)]
    language: StyleLanguage,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    write_cli_result(
        format(&input, args.language, args.indentation),
        args.output_file.as_deref(),
    )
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
        // Expected outputs: prettier 3.10.3 with its defaults and with --use-tabs.
        let input = fixture!("beautify.css");
        assert_eq!(
            format(input, StyleLanguage::Css, Indentation::TwoSpaces).unwrap(),
            fixture!("beautify.css.prettier").trim_end()
        );
        assert_eq!(
            format(input, StyleLanguage::Css, Indentation::OneTab).unwrap(),
            fixture!("beautify.css.prettiertab").trim_end()
        );
        assert_eq!(
            format(fixture!("beautify.scss"), StyleLanguage::Scss, Indentation::TwoSpaces).unwrap(),
            fixture!("beautify.scss.prettier").trim_end()
        );
    }

    #[test]
    fn minifies_like_clean_css() {
        // Expected outputs: clean-css 5.3.3 at level 1, which keeps `/*! ... */` comments.
        assert_eq!(
            format(fixture!("minify.css"), StyleLanguage::Css, Indentation::Minified).unwrap(),
            fixture!("minify.css.cleancss")
        );
        assert_eq!(
            format(
                "/*! license */ a { color : red }",
                StyleLanguage::Css,
                Indentation::Minified
            )
            .unwrap(),
            "/*! license */a{color:red}"
        );
    }

    #[test]
    fn minifying_keeps_descendant_combinators_before_pseudo_classes() {
        assert_eq!(
            minify(".x :hover , a:focus { color : red }", StyleLanguage::Css),
            ".x :hover,a:focus{color:red}"
        );
    }

    #[test]
    fn minifying_scss_drops_line_comments_but_not_urls() {
        assert_eq!(
            minify("// note\na { background: url(http://x/y.png); }\n", StyleLanguage::Scss),
            "a{background:url(http://x/y.png)}"
        );
    }

    #[test]
    fn reports_syntax_errors() {
        let error = format("a { color: red\n", StyleLanguage::Css, Indentation::Minified).unwrap_err();
        assert!(error.starts_with("syntax error at line 2"), "{error}");
    }

    #[test]
    fn invoke_takes_camel_case_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "a{color:red}", "language": "css", "indentation": "fourSpaces"}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "a {\n    color: red;\n}", "succeeded": true})
        );
    }
}
