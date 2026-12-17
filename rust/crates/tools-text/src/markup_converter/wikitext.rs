//! Markdown to MediaWiki wikitext, following the output of pandoc's `mediawiki` writer where wikitext can express
//! the Markdown directly. Paragraphs of a list item are joined with `<br />` and ordered lists always start at 1,
//! as wikitext lists cannot hold blocks or a start number.

use std::collections::HashMap;

use pulldown_cmark::{Alignment, CodeBlockKind, Event, LinkType, Parser, Tag, TagEnd, TextMergeStream};

const FOOTNOTE_START: char = '\u{E000}';
const FOOTNOTE_END: char = '\u{E001}';

#[derive(Default)]
struct Writer {
    buffers: Vec<String>,
    lists: Vec<char>,
    item_paragraphs: Vec<usize>,
    links: Vec<(LinkType, String)>,
    code: Option<(Option<String>, String)>,
    alignments: Vec<Alignment>,
    cell: usize,
    in_head: bool,
    in_table: bool,
    in_heading: bool,
    quote_paragraphs: Vec<usize>,
    footnotes: HashMap<String, String>,
    footnote: Option<String>,
    has_footnotes: bool,
    after_html_block: bool,
}

impl Writer {
    fn out(&mut self) -> &mut String {
        self.buffers.last_mut().expect("the document buffer is never popped")
    }

    fn push(&mut self, text: &str) {
        self.out().push_str(text);
    }

    fn at_line_start(&mut self) -> bool {
        let out = self.out();
        out.is_empty() || out.ends_with('\n')
    }

    fn start_block(&mut self) {
        if !self.lists.is_empty() || self.in_table || !self.quote_paragraphs.is_empty() || self.footnote.is_some() {
            return;
        }
        let separator = if std::mem::take(&mut self.after_html_block) {
            "\n"
        } else {
            "\n\n"
        };
        let out = self.out();
        if !out.is_empty() {
            while !out.ends_with(separator) {
                out.push('\n');
            }
        }
    }

    fn inline_container(&self) -> bool {
        !self.lists.is_empty() || self.in_table || self.in_heading
    }

    fn text(&mut self, text: &str) {
        let mut escaped = escape(text);
        if self.in_table {
            escaped = escaped.replace('|', "&#124;");
        }
        let line_start = self.buffers.len() == 1 && self.at_line_start();
        if needs_nowiki(&escaped) {
            escaped = format!("<nowiki>{escaped}</nowiki>");
        } else if line_start && escaped.starts_with(['*', '#', ':', ';', '=', ' ']) {
            escaped = format!("<nowiki>{}</nowiki>{}", &escaped[..1], &escaped[1..]);
        }
        self.push(&escaped);
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                if let Some(count) = self.item_paragraphs.last_mut() {
                    *count += 1;
                    if *count > 1 {
                        self.push("<br />");
                    }
                } else if let Some(count) = self.quote_paragraphs.last_mut() {
                    *count += 1;
                    if *count > 1 {
                        self.push("\n\n");
                    }
                } else if self.footnote.is_some() {
                    if !self.out().is_empty() {
                        self.push(" ");
                    }
                } else {
                    self.start_block();
                }
            }
            Tag::Heading { level, .. } => {
                self.start_block();
                self.in_heading = true;
                self.push(&"=".repeat(level as usize));
                self.push(" ");
            }
            Tag::BlockQuote(_) => {
                self.start_block();
                self.push("<blockquote>");
                self.quote_paragraphs.push(0);
            }
            Tag::CodeBlock(kind) => {
                self.start_block();
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info.split_whitespace().next().map(str::to_owned),
                    CodeBlockKind::Indented => None,
                };
                self.code = Some((language, String::new()));
            }
            Tag::List(start) => {
                if self.lists.is_empty() {
                    self.start_block();
                }
                self.lists.push(if start.is_some() { '#' } else { '*' });
            }
            Tag::Item => {
                if !self.at_line_start() {
                    self.push("\n");
                }
                let prefix: String = self.lists.iter().collect();
                self.push(&prefix);
                self.push(" ");
                self.item_paragraphs.push(0);
            }
            Tag::FootnoteDefinition(label) => {
                self.footnote = Some(label.to_string());
                self.buffers.push(String::new());
            }
            Tag::Table(alignments) => {
                self.start_block();
                self.alignments = alignments;
                self.in_table = true;
                self.push("{| class=\"wikitable\"\n");
            }
            Tag::TableHead => {
                self.in_head = true;
                self.cell = 0;
                self.push("|-\n");
            }
            Tag::TableRow => {
                self.cell = 0;
                self.push("|-\n");
            }
            Tag::TableCell => {
                self.push(if self.in_head { "! " } else { "| " });
                let style = match self.alignments.get(self.cell) {
                    Some(Alignment::Left) => "left",
                    Some(Alignment::Center) => "center",
                    Some(Alignment::Right) => "right",
                    _ => "",
                };
                if !style.is_empty() {
                    self.push(&format!("style=\"text-align: {style};\"| "));
                }
                self.cell += 1;
            }
            Tag::Emphasis => self.push("''"),
            Tag::Strong => self.push("'''"),
            Tag::Strikethrough => self.push("<s>"),
            Tag::Link {
                link_type, dest_url, ..
            } => {
                self.links.push((link_type, dest_url.to_string()));
                self.buffers.push(String::new());
            }
            Tag::Image { dest_url, .. } => {
                self.links.push((LinkType::Inline, dest_url.to_string()));
                self.buffers.push(String::new());
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(level) => {
                self.in_heading = false;
                self.push(" ");
                self.push(&"=".repeat(level as usize));
            }
            TagEnd::BlockQuote(_) => {
                self.quote_paragraphs.pop();
                self.push("\n</blockquote>");
                self.after_html_block = self.lists.is_empty();
            }
            TagEnd::CodeBlock => {
                let (language, code) = self.code.take().unwrap_or_default();
                let code = code.strip_suffix('\n').unwrap_or(&code).to_owned();
                let block = match language {
                    Some(language) => format!("<syntaxhighlight lang=\"{language}\">{code}</syntaxhighlight>"),
                    None => format!("<pre>{}</pre>", escape(&code)),
                };
                self.push(&block);
                self.after_html_block = self.lists.is_empty();
            }
            TagEnd::List(_) => {
                self.lists.pop();
            }
            TagEnd::Item => {
                self.item_paragraphs.pop();
            }
            TagEnd::FootnoteDefinition => {
                let content = self.buffers.pop().unwrap_or_default();
                if let Some(label) = self.footnote.take() {
                    self.footnotes.insert(label, content);
                }
            }
            TagEnd::Table => {
                self.in_table = false;
                self.push("|}");
            }
            TagEnd::TableHead => self.in_head = false,
            TagEnd::TableCell => self.push("\n"),
            TagEnd::Emphasis => self.push("''"),
            TagEnd::Strong => self.push("'''"),
            TagEnd::Strikethrough => self.push("</s>"),
            TagEnd::Link => {
                let text = self.buffers.pop().unwrap_or_default();
                let (link_type, url) = self.links.pop().unwrap_or((LinkType::Inline, String::new()));
                let link = match link_type {
                    LinkType::Email => format!("[mailto:{url} {text}]"),
                    LinkType::Autolink => url,
                    _ if !url.contains(':') => format!("[[{url}|{text}]]"),
                    _ => format!("[{url} {text}]"),
                };
                self.push(&link);
            }
            TagEnd::Image => {
                let alt = self.buffers.pop().unwrap_or_default();
                let (_, url) = self.links.pop().unwrap_or((LinkType::Inline, String::new()));
                self.push(&format!("[[File:{url}|{alt}]]"));
            }
            _ => {}
        }
    }

    fn event(&mut self, event: Event) {
        if let Some((_, code)) = self.code.as_mut()
            && let Event::Text(text) = &event
        {
            code.push_str(text);
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(code) => {
                let escaped = escape(&code);
                let code = if needs_nowiki(&escaped) {
                    format!("<nowiki>{escaped}</nowiki>")
                } else {
                    escaped
                };
                self.push(&format!("<code>{code}</code>"));
            }
            Event::Html(html) | Event::InlineHtml(html) => self.push(&html),
            Event::FootnoteReference(label) => {
                self.has_footnotes = true;
                self.push(&format!("{FOOTNOTE_START}{label}{FOOTNOTE_END}"));
            }
            Event::SoftBreak => self.push(" "),
            Event::HardBreak => self.push(if self.inline_container() { "<br />" } else { "<br />\n" }),
            Event::Rule => {
                self.after_html_block = false;
                self.start_block();
                self.push("-----");
            }
            Event::TaskListMarker(checked) => self.push(if checked { "☒ " } else { "☐ " }),
            _ => {}
        }
    }

    fn finish(mut self) -> String {
        let mut out = self.buffers.pop().unwrap_or_default();
        if self.has_footnotes {
            let mut resolved = String::with_capacity(out.len());
            let mut rest = out.as_str();
            while let Some(start) = rest.find(FOOTNOTE_START) {
                resolved.push_str(&rest[..start]);
                let after = &rest[start + FOOTNOTE_START.len_utf8()..];
                let end = after.find(FOOTNOTE_END).unwrap_or(after.len());
                let note = self
                    .footnotes
                    .get(&after[..end])
                    .map(String::as_str)
                    .unwrap_or_default();
                resolved.push_str(&format!("<ref>{note}</ref>"));
                rest = &after[(end + FOOTNOTE_END.len_utf8()).min(after.len())..];
            }
            resolved.push_str(rest);
            out = resolved.trim_end().to_owned() + "\n\n<references />";
        }
        out.trim_end().to_owned()
    }
}

/// Characters that wikitext would read as HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Text holding wiki markup (`''`, links, templates, signatures, magic words) is kept literal with `<nowiki>`.
fn needs_nowiki(text: &str) -> bool {
    ["''", "[", "]", "{{", "}}", "~~~", "__"]
        .iter()
        .any(|markup| text.contains(markup))
}

pub fn from_markdown(markdown: &str) -> String {
    let mut writer = Writer {
        buffers: vec![String::new()],
        ..Writer::default()
    };
    for event in TextMergeStream::new(Parser::new_ext(markdown, super::markdown_options())) {
        writer.event(event);
    }
    writer.finish()
}
