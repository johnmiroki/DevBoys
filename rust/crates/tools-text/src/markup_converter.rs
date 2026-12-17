mod wikitext;

use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use pulldown_cmark::{Options, Parser, html};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "MarkupConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E3BA}'),
        strings: "MarkupConverter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert_request(&r))),
        _ => unknown_operation(op),
    }
}

/// MediaWiki wikitext is only an output: reading it needs a wikitext parser, and the pure-Rust one
/// (parse-wiki-text) is not under one of the licences this project accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum SourceFormat {
    #[default]
    #[value(name = "markdown")]
    Markdown,
    #[value(name = "html")]
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum TargetFormat {
    #[value(name = "markdown")]
    Markdown,
    #[default]
    #[value(name = "html")]
    Html,
    /// MediaWiki wikitext.
    #[value(name = "wikitext")]
    Wikitext,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    pub from: SourceFormat,
    pub to: TargetFormat,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn convert_request(request: &ConvertRequest) -> ConvertResponse {
    match convert(&request.input, request.from, request.to) {
        Ok(output) => ConvertResponse { output, error: None },
        Err(error) => ConvertResponse {
            output: String::new(),
            error: Some(error),
        },
    }
}

/// GitHub Flavored Markdown: tables, strikethrough, task lists and footnotes on top of CommonMark.
fn markdown_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
}

/// CommonMark HTML as pulldown-cmark writes it, without the preview's GitHub styling and code highlighting.
pub fn markdown_to_html(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut out, Parser::new_ext(markdown, markdown_options()));
    out
}

pub fn html_to_markdown(html: &str) -> Result<String, String> {
    let converter = htmd::HtmlToMarkdown::builder()
        .options(htmd::options::Options {
            hr_style: htmd::options::HrStyle::Dashes,
            bullet_list_marker: htmd::options::BulletListMarker::Dash,
            ul_bullet_spacing: 1,
            ol_number_spacing: 1,
            nesting_depth_limit: htmd::options::NestingDepthLimit::Error(512),
            ..htmd::options::Options::default()
        })
        .skip_tags(vec!["script", "style", "head"])
        .build();
    converter.convert(html).map_err(|e| e.to_string())
}

pub fn markdown_to_wikitext(markdown: &str) -> String {
    wikitext::from_markdown(markdown)
}

pub fn convert(input: &str, from: SourceFormat, to: TargetFormat) -> Result<String, String> {
    match (from, to) {
        (SourceFormat::Markdown, TargetFormat::Markdown) | (SourceFormat::Html, TargetFormat::Html) => {
            Ok(input.to_owned())
        }
        (SourceFormat::Markdown, TargetFormat::Html) => Ok(markdown_to_html(input)),
        (SourceFormat::Markdown, TargetFormat::Wikitext) => Ok(markdown_to_wikitext(input)),
        (SourceFormat::Html, TargetFormat::Markdown) => html_to_markdown(input),
        (SourceFormat::Html, TargetFormat::Wikitext) => html_to_markdown(input).map(|md| markdown_to_wikitext(&md)),
    }
}

/// Convert markup between Markdown, HTML and MediaWiki wikitext (wikitext is output only).
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The text to convert, or a path to a file holding it ('-' reads stdin).
    #[arg(short, long, required = true)]
    input: String,
    /// Format of the input.
    #[arg(short, long, value_enum, default_value_t)]
    from: SourceFormat,
    /// Format to convert to.
    #[arg(short, long, value_enum, default_value_t)]
    to: TargetFormat,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    match convert(&input, args.from, args.to) {
        Ok(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{error}");
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests;
