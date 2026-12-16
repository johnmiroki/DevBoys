mod ascii_table;
mod attributes;
mod blocks;
mod colorcode;
mod emoji_table;
mod grid_table;
mod inlines;
mod media;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use blocks::{ListStyle, Marker, Prepared};
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, data_types, unknown_operation};
use pulldown_cmark::{BlockQuoteKind, BrokenLink, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "MarkdownPreview",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0112}'),
        strings: "MarkdownPreview",
        accepted_data_types: &[data_types::MARKDOWN],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "render" => call(payload, |r: RenderRequest| {
            Ok(RenderResponse {
                html: render(&r.markdown, r.theme),
            })
        }),
        _ => unknown_operation(op),
    }
}

const GITHUB_MARKDOWN_TEMPLATE: &str = include_str!("../assets/github-markdown.html");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkdownPreviewTheme {
    Dark,
    #[default]
    Light,
}

impl MarkdownPreviewTheme {
    fn name(self) -> &'static str {
        match self {
            MarkdownPreviewTheme::Dark => "dark",
            MarkdownPreviewTheme::Light => "light",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequest {
    pub markdown: String,
    pub theme: MarkdownPreviewTheme,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderResponse {
    /// A complete HTML document styled like GitHub. It contains the markdown's raw HTML
    /// as is, so it must be shown in a sandboxed frame without script access.
    pub html: String,
}

/// Renders the markdown into the GitHub-styled HTML page of the original.
pub fn render(markdown: &str, theme: MarkdownPreviewTheme) -> String {
    GITHUB_MARKDOWN_TEMPLATE
        .replace("{{renderTheme}}", theme.name())
        .replace("{{htmlBody}}", &body_html(markdown, theme))
}

fn parser_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM
        | Options::ENABLE_DEFINITION_LIST
        | Options::ENABLE_SUPERSCRIPT
        | Options::ENABLE_SUBSCRIPT
}

struct Footnote<'a> {
    label: CowStr<'a>,
    events: Vec<Event<'a>>,
}

fn footnote_key(label: &str) -> String {
    label.to_lowercase()
}

fn alert_name(kind: BlockQuoteKind) -> (&'static str, &'static str) {
    match kind {
        BlockQuoteKind::Note => ("note", "Note"),
        BlockQuoteKind::Tip => ("tip", "Tip"),
        BlockQuoteKind::Important => ("important", "Important"),
        BlockQuoteKind::Warning => ("warning", "Warning"),
        BlockQuoteKind::Caution => ("caution", "Caution"),
    }
}

/// Renders the markdown body as the original's Markdig pipeline does, with the light theme for
/// code highlighting.
pub fn markdown_to_html(markdown: &str) -> String {
    body_html(markdown, MarkdownPreviewTheme::Light)
}

type Events<'a> = Vec<(Event<'a>, Range<usize>)>;

/// Parses with pulldown-cmark and adds what Markdig's extensions render on top of it. Headings
/// are parsed twice: their identifiers must be known before reference links to them resolve.
fn body_html(markdown: &str, theme: MarkdownPreviewTheme) -> String {
    let prepared = blocks::prepare(markdown);
    let ctx = inlines::Context {
        source: &prepared.source,
        inserted_escapes: &prepared.inserted_escapes,
        abbreviations: &prepared.abbreviations,
    };
    let first_pass: Events = Parser::new_ext(&prepared.source, parser_options())
        .into_offset_iter()
        .collect();
    let (_, headings) = inlines::transform(&ctx, first_pass);
    let heading_links = inlines::heading_links(&headings);
    let callback = |link: BrokenLink<'_>| {
        heading_links
            .get(&inlines::heading_link_key(&link.reference))
            .map(|url| (CowStr::from(url.clone()), CowStr::from("")))
    };
    let events: Events = Parser::new_with_broken_link_callback(&prepared.source, parser_options(), Some(callback))
        .into_offset_iter()
        .collect();
    let (events, _) = inlines::transform(&ctx, events);
    render_events(definition_lists(events), &prepared, theme)
        .replace(&format!("{JOIN_NEXT_LINE}\n"), "")
        .replace(JOIN_NEXT_LINE, "")
}

/// Follows HTML whose next block Markdig writes on the same line; the pulldown-cmark writer
/// would start that block on a new line. Removed with the line break after it.
const JOIN_NEXT_LINE: &str = "\u{E001}\u{E002}";

fn is_counted_block(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::BlockQuote(_)
            | Tag::List(_)
            | Tag::Item
            | Tag::FootnoteDefinition(_)
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::Table(_)
    )
}

fn is_counted_block_end(tag: &TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::BlockQuote(_)
            | TagEnd::List(_)
            | TagEnd::Item
            | TagEnd::FootnoteDefinition
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::Table
    )
}

/// The index of the event that closes the one at `start`.
fn matching_end(events: &[(Event, Range<usize>)], start: usize) -> usize {
    let mut depth = 0usize;
    for (i, (event, _)) in events.iter().enumerate().skip(start) {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    events.len() - 1
}

enum DefinitionChild {
    Paragraph(Range<usize>),
    Inline(Range<usize>),
    Block,
}

/// Markdig renders each line of a definition term as its own `<dt>`, writes a definition that is
/// one paragraph without `<p>`, and wraps the paragraphs of any other definition in `<p>`.
fn definition_lists(events: Events) -> Events {
    let mut out: Events = Vec::with_capacity(events.len());
    let mut i = 0;
    while i < events.len() {
        match &events[i].0 {
            Event::Start(Tag::DefinitionListTitle) => {
                let end = matching_end(&events, i);
                let mut depth = 0usize;
                for (event, range) in &events[i..=end] {
                    match event {
                        Event::Start(_) => depth += 1,
                        Event::End(_) => depth -= 1,
                        Event::SoftBreak if depth == 1 => {
                            out.push((Event::InlineHtml("</dt>\n<dt>".into()), range.clone()));
                            continue;
                        }
                        _ => {}
                    }
                    out.push((event.clone(), range.clone()));
                }
                i = end + 1;
            }
            Event::Start(Tag::DefinitionListDefinition) => {
                let end = matching_end(&events, i);
                let inner = definition_lists(events[i + 1..end].to_vec());
                let mut children = Vec::new();
                let mut j = 0;
                while j < inner.len() {
                    match &inner[j].0 {
                        Event::Start(Tag::Paragraph) => {
                            let close = matching_end(&inner, j);
                            children.push(DefinitionChild::Paragraph(j..close));
                            j = close + 1;
                        }
                        Event::Start(tag) if !inlines::is_inline_tag(tag) => {
                            j = matching_end(&inner, j) + 1;
                            children.push(DefinitionChild::Block);
                        }
                        event if inlines::is_inline_event(event) => {
                            let start = j;
                            let mut depth = 0usize;
                            while j < inner.len() {
                                match &inner[j].0 {
                                    Event::Start(tag) if inlines::is_inline_tag(tag) => depth += 1,
                                    Event::End(_) if depth > 0 => depth -= 1,
                                    event if depth == 0 && !inlines::is_inline_event(event) => break,
                                    _ => {}
                                }
                                j += 1;
                            }
                            children.push(DefinitionChild::Inline(start..j));
                        }
                        _ => {
                            children.push(DefinitionChild::Block);
                            j += 1;
                        }
                    }
                }
                out.push(events[i].clone());
                let simple = children.len() == 1;
                let mut next = 0;
                for child in &children {
                    match child {
                        DefinitionChild::Paragraph(range) if simple => {
                            out.extend(inner[next..range.start].iter().cloned());
                            out.extend(inner[range.start + 1..range.end].iter().cloned());
                            next = range.end + 1;
                        }
                        DefinitionChild::Inline(range) if !simple => {
                            out.extend(inner[next..range.start].iter().cloned());
                            let source = inner[range.start].1.clone();
                            out.push((Event::Start(Tag::Paragraph), source.clone()));
                            out.extend(inner[range.clone()].iter().cloned());
                            out.push((Event::End(TagEnd::Paragraph), source));
                            next = range.end;
                        }
                        _ => {}
                    }
                }
                out.extend(inner[next..].iter().cloned());
                out.push(events[end].clone());
                i = end + 1;
            }
            _ => {
                out.push(events[i].clone());
                i += 1;
            }
        }
    }
    out
}

fn marker_html(marker: &Marker, theme: MarkdownPreviewTheme) -> String {
    match marker {
        Marker::ContainerOpen(attributes) => format!("<div{}>{JOIN_NEXT_LINE}", attributes.to_html()),
        Marker::ContainerClose => "</div>\n".to_string(),
        Marker::FigureOpen => "<figure>\n".to_string(),
        Marker::FigureCaption(caption) => format!("<figcaption>{}</figcaption>\n", inline_html(caption, theme)),
        Marker::FigureClose => "</figure>\n".to_string(),
        Marker::FooterOpen => "<footer>".to_string(),
        Marker::FooterClose => "</footer>\n".to_string(),
        Marker::GridTable(table) => table.to_html(|cell| inline_html(cell, theme)),
    }
}

/// Markdown rendered without the `<p>` around a lone paragraph, for figure captions and table
/// cells.
fn inline_html(markdown: &str, theme: MarkdownPreviewTheme) -> String {
    let html = body_html(markdown, theme);
    let trimmed = html.trim_end_matches('\n');
    trimmed
        .strip_prefix("<p>")
        .and_then(|inner| inner.strip_suffix("</p>"))
        .unwrap_or(trimmed)
        .to_string()
}

/// Escapes `<` and `&` only, as Markdig writes diagram blocks.
fn soft_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// Code as Markdig renders it: diagrams in a `<div>`, languages ColorCode knows as highlighted
/// HTML, and blocks with generic attributes with them on `<code>`. `None` leaves pulldown-cmark's
/// `<pre><code>` block.
fn code_block_html(kind: &CodeBlockKind, code: &str, theme: MarkdownPreviewTheme) -> Option<String> {
    let CodeBlockKind::Fenced(info) = kind else {
        return None;
    };
    let (info, attributes) = attributes::parse_trailing_attributes(info.trim());
    let language = info.split_whitespace().next();
    if let Some(language @ ("mermaid" | "nomnoml")) = language {
        let mut attributes = attributes.unwrap_or_default();
        attributes.classes.push(language.to_string());
        return Some(format!("<div{}>{}</div>\n", attributes.to_html(), soft_escape(code)));
    }
    if let Some(language) = language {
        let normalized = code.replace("\r\n", "\n");
        let lines = normalized.strip_suffix('\n').unwrap_or(&normalized);
        let highlighted = colorcode::highlight(
            lines,
            &language.replace("language-", ""),
            theme == MarkdownPreviewTheme::Dark,
        );
        if highlighted.is_some() {
            return highlighted;
        }
    }
    let mut attributes = attributes?;
    if let Some(language) = language {
        attributes.classes.push(format!("language-{language}"));
    }
    Some(format!(
        "<pre><code{}>{}</code></pre>\n",
        attributes.to_html(),
        attributes::escape_html(code)
    ))
}

fn ordered_list_html(style: ListStyle) -> String {
    match style.start {
        1 => format!("<ol type=\"{}\">\n", style.kind),
        start => format!("<ol type=\"{}\" start=\"{start}\">\n", style.kind),
    }
}

/// Renders the events. Footnotes are numbered by first reference and collected at the end in a
/// `footnotes` section, as GitHub does and as the template's CSS expects; pulldown-cmark would
/// otherwise render each definition where it is written. Alerts get the title paragraph that
/// GitHub renders, which pulldown-cmark drops. Block markers become their elements.
fn render_events(events: Events, prepared: &Prepared, theme: MarkdownPreviewTheme) -> String {
    let mut body = Vec::new();
    let mut definitions = Vec::new();
    let mut current: Option<Footnote> = None;
    let mut numbers: HashMap<String, (usize, usize)> = HashMap::new();
    let mut depth = 0usize;
    let mut implicit_paragraph_depths: Vec<usize> = Vec::new();
    let mut skip_paragraph_end = false;

    let mut events = events.into_iter();
    while let Some((event, range)) = events.next() {
        let event = match event {
            Event::Start(Tag::FootnoteDefinition(label)) => {
                current = Some(Footnote {
                    label,
                    events: Vec::new(),
                });
                continue;
            }
            Event::End(TagEnd::FootnoteDefinition) => {
                definitions.extend(current.take());
                continue;
            }
            Event::FootnoteReference(label) => {
                let next = numbers.len() + 1;
                let (number, references) = numbers.entry(footnote_key(&label)).or_insert((next, 0));
                *references += 1;
                let id = match *references {
                    1 => format!("fnref-{number}"),
                    n => format!("fnref-{number}-{n}"),
                };
                Event::InlineHtml(
                    format!("<sup class=\"footnote-ref\"><a href=\"#fn-{number}\" id=\"{id}\">{number}</a></sup>")
                        .into(),
                )
            }
            Event::Start(Tag::BlockQuote(Some(kind))) => {
                depth += 1;
                let (class, title) = alert_name(kind);
                Event::Html(
                    format!(
                        "<div class=\"markdown-alert markdown-alert-{class}\">\n<p class=\"markdown-alert-title\">{title}</p>\n"
                    )
                    .into(),
                )
            }
            Event::End(TagEnd::BlockQuote(Some(_))) => {
                depth -= 1;
                Event::Html("</div>\n".into())
            }
            Event::Html(html) => match prepared.marker(&html) {
                Some(marker) => {
                    match marker {
                        Marker::FooterOpen => implicit_paragraph_depths.push(depth),
                        Marker::FooterClose => {
                            implicit_paragraph_depths.pop();
                        }
                        _ => {}
                    }
                    Event::Html(marker_html(marker, theme).into())
                }
                None => Event::Html(html),
            },
            Event::Start(Tag::CodeBlock(kind)) => {
                let mut inner = Vec::new();
                let mut code = String::new();
                for (event, _) in events.by_ref() {
                    if matches!(event, Event::End(TagEnd::CodeBlock)) {
                        break;
                    }
                    if let Event::Text(text) = &event {
                        code.push_str(text);
                    }
                    inner.push(event);
                }
                let target = current.as_mut().map_or(&mut body, |footnote| &mut footnote.events);
                match code_block_html(&kind, &code, theme) {
                    Some(html) => target.push(Event::Html(html.into())),
                    None => {
                        target.push(Event::Start(Tag::CodeBlock(kind)));
                        target.extend(inner);
                        target.push(Event::End(TagEnd::CodeBlock));
                    }
                }
                continue;
            }
            Event::Start(Tag::List(Some(_))) if prepared.list_items.contains_key(&range.start) => {
                depth += 1;
                Event::Html(ordered_list_html(prepared.list_items[&range.start]).into())
            }
            Event::Start(Tag::Paragraph) if implicit_paragraph_depths.last() == Some(&depth) => {
                skip_paragraph_end = true;
                continue;
            }
            Event::End(TagEnd::Paragraph) if skip_paragraph_end => {
                skip_paragraph_end = false;
                continue;
            }
            Event::Start(tag) => {
                if is_counted_block(&tag) {
                    depth += 1;
                }
                Event::Start(tag)
            }
            Event::End(tag) => {
                if is_counted_block_end(&tag) {
                    depth -= 1;
                }
                Event::End(tag)
            }
            event => event,
        };
        current
            .as_mut()
            .map_or(&mut body, |footnote| &mut footnote.events)
            .push(event);
    }

    let mut output = String::new();
    html::push_html(&mut output, body.into_iter());

    let mut referenced: Vec<(usize, Footnote)> = definitions
        .into_iter()
        .filter_map(|footnote| {
            numbers
                .get(&footnote_key(&footnote.label))
                .map(|&(number, _)| (number, footnote))
        })
        .collect();
    if referenced.is_empty() {
        return output;
    }
    referenced.sort_by_key(|(number, _)| *number);
    referenced.dedup_by_key(|(number, _)| *number);

    output.push_str("<section class=\"footnotes\">\n<ol>\n");
    for (number, footnote) in referenced {
        let mut content = String::new();
        html::push_html(&mut content, footnote.events.into_iter());
        let back_reference = format!(" <a href=\"#fnref-{number}\" class=\"footnote-backref\">↩</a>");
        match content.strip_suffix("</p>\n") {
            Some(before) => content = format!("{before}{back_reference}</p>\n"),
            None => content.push_str(&back_reference),
        }
        output.push_str(&format!("<li id=\"fn-{number}\">\n{content}</li>\n"));
    }
    output.push_str("</ol>\n</section>\n");
    output
}

static HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s").unwrap());
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*.*\*\*").unwrap());
static ITALIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*.*\*").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[.*\]\(.*\)").unwrap());
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[.*\]\(.*\)").unwrap());
static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(\|.*)*\|$").unwrap());

/// Detection limit of the original: the regular expressions are too expensive on large text.
const MAX_DETECTION_LENGTH: usize = 10_000;

/// Whether the text looks like markdown, as the original `MarkdownDataTypeDetector` decides
/// for smart detection.
pub fn looks_like_markdown(text: &str) -> bool {
    text.encode_utf16().count() <= MAX_DETECTION_LENGTH
        && [&HEADER, &BOLD, &ITALIC, &LINK, &IMAGE, &TABLE]
            .iter()
            .any(|regex| regex.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_markdown() {
        for (input, expected) in [
            ("", false),
            (" ", false),
            ("{ \"title\": \"example glossary\" }", false),
            ("[ \"title\", \"example glossary\" ]", false),
            ("Some random text", false),
            ("# Header 1", true),
            ("#####  Header 5", true),
            ("Some **bold** text", true),
            ("Some *italic* text", true),
            (
                "Some text with a [link](https://www.youtube.com/watch?v=dQw4w9WgXcQ&pp=ygUJcmljayByb2xs)",
                true,
            ),
            ("![logo](logo.png)", true),
            ("| name | description |", true),
            (
                "| name | description |\n|-|-|\n| DevToys.Tools | A set of offline tools installed by default with DevToys. |",
                true,
            ),
            ("text\n# not at the start of the string", false),
        ] {
            assert_eq!(looks_like_markdown(input), expected, "{input:?}");
        }
    }

    #[test]
    fn does_not_detect_large_text() {
        let text = format!("# Title\n{}", "a".repeat(MAX_DETECTION_LENGTH));
        assert!(!looks_like_markdown(&text));
    }

    #[test]
    fn renders_into_themed_template() {
        let page = render("# Hello", MarkdownPreviewTheme::Dark);
        assert!(page.starts_with("<!doctype html>"));
        assert!(page.contains("<div class=\"root\" data-theme=\"dark\">"));
        assert!(page.contains("<h1 id=\"hello\">Hello</h1>"));
        assert!(!page.contains("{{"));
        assert!(render("", MarkdownPreviewTheme::Light).contains("data-theme=\"light\""));
    }

    #[test]
    fn renders_github_extensions() {
        let html =
            markdown_to_html("| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n\n~~gone~~ ~sub~ ^sup^");
        assert!(html.contains("<table>"), "{html}");
        assert!(html.contains("<td>1</td>"), "{html}");
        assert!(html.contains("type=\"checkbox\" checked=\"\""), "{html}");
        assert!(html.contains("<del>gone</del>"), "{html}");
        assert!(html.contains("<sub>sub</sub>"), "{html}");
        assert!(html.contains("<sup>sup</sup>"), "{html}");
    }

    #[test]
    fn keeps_intraword_sub_and_superscript_literal() {
        assert_eq!(markdown_to_html("H~2~O x^2^"), "<p>H~2~O x^2^</p>\n");
    }

    #[test]
    fn renders_alerts_with_title() {
        assert_eq!(
            markdown_to_html("> [!WARNING]\n> Careful"),
            "<div class=\"markdown-alert markdown-alert-warning\">\n<p class=\"markdown-alert-title\">Warning</p>\n<p>Careful</p>\n</div>\n"
        );
        assert!(markdown_to_html("> quote").starts_with("<blockquote>"));
    }

    #[test]
    fn renders_math_as_tex_spans() {
        assert_eq!(
            markdown_to_html("$x$"),
            "<p><span class=\"math math-inline\">x</span></p>\n"
        );
    }

    #[test]
    fn matches_footnote_labels_case_insensitively() {
        let html = markdown_to_html("Text[^A].\n\n[^a]: Note.");
        assert!(
            html.contains("<li id=\"fn-1\">\n<p>Note. <a href=\"#fnref-1\""),
            "{html}"
        );
    }

    #[test]
    fn renders_smart_punctuation() {
        assert_eq!(markdown_to_html("\"quoted\" -- wait..."), "<p>“quoted” – wait…</p>\n");
    }

    #[test]
    fn omits_yaml_front_matter() {
        let html = markdown_to_html("---\ntitle: Hidden\n---\n\nVisible");
        assert_eq!(html, "<p>Visible</p>\n");
    }

    #[test]
    fn collects_footnotes_at_the_end() {
        let html =
            markdown_to_html("[^b]: Second.\n\nText[^a] and[^b] again[^a].\n\n[^a]: First.\n\n[^unused]: Never.");
        assert_eq!(
            html,
            "<p>Text<sup class=\"footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1\">1</a></sup> and\
             <sup class=\"footnote-ref\"><a href=\"#fn-2\" id=\"fnref-2\">2</a></sup> again\
             <sup class=\"footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1-2\">1</a></sup>.</p>\n\
             <section class=\"footnotes\">\n<ol>\n\
             <li id=\"fn-1\">\n<p>First. <a href=\"#fnref-1\" class=\"footnote-backref\">↩</a></p>\n</li>\n\
             <li id=\"fn-2\">\n<p>Second. <a href=\"#fnref-2\" class=\"footnote-backref\">↩</a></p>\n</li>\n\
             </ol>\n</section>\n"
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("render", serde_json::json!({"markdown": "*hi*", "theme": "light"})).unwrap();
        let html = response["html"].as_str().unwrap();
        assert!(html.contains("<em>hi</em>"));
        assert!(html.contains("data-theme=\"light\""));
    }

    #[test]
    fn headings_get_auto_identifiers_like_markdig() {
        assert!(markdown_to_html("# Hello World").contains("<h1 id=\"hello-world\">"));
    }

    #[test]
    fn bare_urls_become_links_like_markdig() {
        let html = markdown_to_html("Visit https://example.com and www.example.com");
        assert!(html.contains("<a href=\"https://example.com\">"), "{html}");
        assert!(html.contains("<a href=\"http://www.example.com\">"), "{html}");
    }

    #[test]
    fn emoji_shortcodes_render_like_markdig() {
        assert_eq!(markdown_to_html(":smile:"), "<p>😄</p>\n");
    }

    #[test]
    fn emphasis_extras_render_like_markdig() {
        let html = markdown_to_html("==mark== ++ins++");
        assert!(html.contains("<mark>mark</mark>"), "{html}");
        assert!(html.contains("<ins>ins</ins>"), "{html}");
    }

    /// Expected HTML is what Markdig 0.34 writes: copied from its spec files where they have the
    /// case, otherwise worked out from its parser and renderer sources.
    fn assert_renders(markdown: &str, expected: &str) {
        assert_eq!(markdown_to_html(markdown), expected, "{markdown:?}");
    }

    #[test]
    fn renders_custom_containers() {
        assert_renders(
            ":::spoiler\nThis is a *spoiler*\n:::",
            "<div class=\"spoiler\"><p>This is a <em>spoiler</em></p>\n</div>\n",
        );
        assert_renders(
            ":::\nThis is a regular div\n:::",
            "<div><p>This is a regular div</p>\n</div>\n",
        );
        assert_renders(
            ":::spoiler {#myspoiler myprop=yes}\nThis is a spoiler\n:::",
            "<div id=\"myspoiler\" class=\"spoiler\" myprop=\"yes\"><p>This is a spoiler</p>\n</div>\n",
        );
        assert_renders(
            "::: note\nA **note**\n\n```\ncode\n```\n:::\n\nAfter",
            "<div class=\"note\"><p>A <strong>note</strong></p>\n<pre><code>code\n</code></pre>\n</div>\n<p>After</p>\n",
        );
    }

    #[test]
    fn nests_custom_containers() {
        // Markdig closes the innermost container whose fence is at most as long.
        assert_renders(
            "::::outer\n:::inner\nText\n:::\n::::",
            "<div class=\"outer\"><div class=\"inner\"><p>Text</p>\n</div>\n</div>\n",
        );
    }

    #[test]
    fn renders_figures_footers_and_citations() {
        assert_renders(
            "^^^\nThis is a figure\n^^^ This is a *caption*",
            "<figure>\n<p>This is a figure</p>\n<figcaption>This is a <em>caption</em></figcaption>\n</figure>\n",
        );
        assert_renders(
            "^^ This is a footer\n^^ multi-line",
            "<footer>This is a footer\nmulti-line</footer>\n",
        );
        assert_renders(
            "This is a \"\"citation of someone\"\"",
            "<p>This is a <cite>citation of someone</cite></p>\n",
        );
    }

    #[test]
    fn renders_emphasis_extras() {
        assert_renders(
            "==marked== ++inserted++",
            "<p><mark>marked</mark> <ins>inserted</ins></p>\n",
        );
        assert_renders(
            "This is a text ::with special emphasis::",
            "<p>This is a text <span>with special emphasis</span></p>\n",
        );
        assert_renders("~~deleted~~", "<p><del>deleted</del></p>\n");
    }

    #[test]
    fn renders_abbreviations() {
        assert_renders(
            "*[HTML]: Hypertext Markup Language\n\nLater in a text we are using HTML and it becomes an abbr tag HTML",
            "<p>Later in a text we are using <abbr title=\"Hypertext Markup Language\">HTML</abbr> and it becomes an abbr tag <abbr title=\"Hypertext Markup Language\">HTML</abbr></p>\n",
        );
        assert_renders(
            "*[SCO]: First\n*[SCOM]: Second\n\nSCOM",
            "<p><abbr title=\"Second\">SCOM</abbr></p>\n",
        );
        assert_renders(
            "*[1A]: First\n\nWe should not abbreviate 1.1A or 11A!",
            "<p>We should not abbreviate 1.1A or 11A!</p>\n",
        );
    }

    #[test]
    fn renders_lettered_and_roman_lists() {
        assert_renders(
            "b. First item\nc. Second item",
            "<ol type=\"a\" start=\"2\">\n<li>First item</li>\n<li>Second item</li>\n</ol>\n",
        );
        assert_renders(
            "a. First item1\nb. Second item\nA. First item2",
            "<ol type=\"a\">\n<li>First item1</li>\n<li>Second item</li>\n</ol>\n<ol type=\"A\">\n<li>First item2</li>\n</ol>\n",
        );
        assert_renders(
            "i. First item\nii. Second item\niii. Third item\niv. Last item",
            "<ol type=\"i\">\n<li>First item</li>\n<li>Second item</li>\n<li>Third item</li>\n<li>Last item</li>\n</ol>\n",
        );
    }

    #[test]
    fn renders_definition_lists() {
        assert_renders(
            "Term2\nTerm3 *with some inline*\n:   This is another definition for term2",
            "<dl>\n<dt>Term2</dt>\n<dt>Term3 <em>with some inline</em></dt>\n<dd>This is another definition for term2</dd>\n</dl>\n",
        );
    }

    #[test]
    fn renders_diagrams_as_text_blocks() {
        assert_renders(
            "```mermaid\ngraph TD;\n    A-->B;\n```",
            "<div class=\"mermaid\">graph TD;\n    A-->B;\n</div>\n",
        );
    }

    #[test]
    fn applies_generic_attributes() {
        assert_renders(
            "# This is a heading # {#heading-link2}",
            "<h1 id=\"heading-link2\">This is a heading</h1>\n",
        );
        assert_renders(
            "[This is a link](http://google.com){#a-link .myclass data-lang=fr data-value=\"This is a value\"}",
            "<p><a href=\"http://google.com\" id=\"a-link\" class=\"myclass\" data-lang=\"fr\" data-value=\"This is a value\">This is a link</a></p>\n",
        );
        assert_renders(
            "{#fenced-id .fenced-class}\n~~~\nThis is a fenced with attached attributes\n~~~ ",
            "<pre><code id=\"fenced-id\" class=\"fenced-class\">This is a fenced with attached attributes\n</code></pre>\n",
        );
    }

    #[test]
    fn links_to_headings_by_their_text() {
        assert_renders(
            "# This is a heading\n\n[This is a heading]",
            "<h1 id=\"this-is-a-heading\">This is a heading</h1>\n<p><a href=\"#this-is-a-heading\">This is a heading</a></p>\n",
        );
        assert_renders("# A\n# A", "<h1 id=\"a\">A</h1>\n<h1 id=\"a-1\">A</h1>\n");
    }

    #[test]
    fn renders_smileys_and_arrows() {
        assert_renders("Hello :) <- -> =>", "<p>Hello 😃 ← → ⇒</p>\n");
        assert_renders("not:smile:inside", "<p>not:smile:inside</p>\n");
    }

    #[test]
    fn links_bare_urls_only_at_word_starts() {
        assert_renders(
            "mail me at mailto:a@b.com or xhttp://no.link",
            "<p>mail me at <a href=\"mailto:a@b.com\">a@b.com</a> or xhttp://no.link</p>\n",
        );
        assert_renders(
            "(www.example.com)",
            "<p>(<a href=\"http://www.example.com\">www.example.com</a>)</p>\n",
        );
    }

    #[test]
    fn pairs_smart_quotes_within_a_block() {
        // Markdig writes the same characters as entities such as &ldquo;.
        assert_renders(
            "'single' and \"double\" -- and --- dashes",
            "<p>‘single’ and “double” – and — dashes</p>\n",
        );
        assert_renders("an \"unmatched quote", "<p>an \"unmatched quote</p>\n");
    }

    #[test]
    fn renders_grid_tables() {
        assert_renders(
            "+---------+---------+\n| This is | a table |\n+=========+=========+\n| *cell*  | two     |\n+---------+---------+",
            "<table>\n<col style=\"width:50%\" />\n<col style=\"width:50%\" />\n<thead>\n<tr>\n<th>This is</th>\n<th>a table</th>\n</tr>\n</thead>\n\
             <tbody>\n<tr>\n<td><em>cell</em></td>\n<td>two</td>\n</tr>\n</tbody>\n</table>\n",
        );
    }

    #[test]
    fn renders_media_links() {
        assert_renders(
            "![video](https://www.youtube.com/watch?v=mswPy5bt3TQ)",
            "<p><iframe src=\"https://www.youtube.com/embed/mswPy5bt3TQ\" class=\"youtube\" width=\"500\" height=\"281\" frameborder=\"0\" allowfullscreen=\"\"></iframe></p>\n",
        );
        assert_renders("![logo](logo.png)", "<p><img src=\"logo.png\" alt=\"logo\" /></p>\n");
    }

    #[test]
    fn highlights_code_like_colorcode() {
        // Byte-for-byte what Markdown.ColorCode 2.1 writes with its DefaultLight and DefaultDark styles.
        assert_eq!(
            markdown_to_html("```csharp\nvar x = 1;\n```"),
            "<div style=\"color:#000000;background-color:#FFFFFF;\"><pre>\n<span style=\"color:#0000FF;\">var</span> x = <span>1</span>;\n</pre></div>"
        );
        let dark = body_html("```csharp\n// note\n```", MarkdownPreviewTheme::Dark);
        assert!(
            dark.starts_with("<div style=\"color:#DADADA;background-color:#1E1E1E;\"><pre>"),
            "{dark}"
        );
        assert!(dark.contains("<span style=\"color:#57A64A;\">// note</span>"), "{dark}");
        assert_renders(
            "```rust\nfn main() {}\n```",
            "<pre><code class=\"language-rust\">fn main() {}\n</code></pre>\n",
        );
    }
}
