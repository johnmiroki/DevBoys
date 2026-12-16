//! Line-based pass for the block extensions of Markdig that pulldown-cmark has no syntax for:
//! custom containers (`:::`), figures (`^^^`), footers (`^^`), abbreviation definitions
//! (`*[HTML]: ...`) and lettered or roman ordered lists (`a.`, `iv.`).
//!
//! Fences become HTML comment lines that pulldown-cmark parses as HTML blocks, which can interrupt
//! a paragraph and end on their own line, so the markdown between them is parsed as usual. The
//! renderer swaps each comment for the element it stands for.

use std::collections::{HashMap, HashSet};

use super::attributes::{Attributes, parse_trailing_attributes};
use super::grid_table::{self, GridTable};

const MARKER_START: &str = "<!--\u{E000}";
const MARKER_END: &str = "-->";

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Marker {
    ContainerOpen(Attributes),
    ContainerClose,
    FigureOpen,
    FigureCaption(String),
    FigureClose,
    FooterOpen,
    FooterClose,
    GridTable(GridTable),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ListStyle {
    pub kind: char,
    pub start: u32,
}

#[derive(Debug, Default)]
pub(super) struct Prepared {
    pub source: String,
    pub markers: Vec<Marker>,
    pub abbreviations: Vec<(String, String)>,
    /// Lettered and roman list items, by the offset of their marker in `source`.
    pub list_items: HashMap<usize, ListStyle>,
    /// Backslashes inserted to keep pulldown-cmark from reading `:` lines as definitions.
    pub inserted_escapes: HashSet<usize>,
}

impl Prepared {
    /// The marker an HTML block stands for, if it is one of ours.
    pub fn marker(&self, html: &str) -> Option<&Marker> {
        let index = html
            .trim()
            .strip_prefix(MARKER_START)?
            .strip_suffix(MARKER_END)?
            .parse::<usize>()
            .ok()?;
        self.markers.get(index)
    }
}

struct CodeFence {
    fence: char,
    count: usize,
    prefix: String,
    open_blocks: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Container,
    Figure,
}

struct OpenBlock {
    kind: BlockKind,
    count: usize,
    prefix: String,
}

#[derive(Clone, Copy)]
struct OrderedItem {
    indent: usize,
    kind: char,
    delimiter: char,
}

#[derive(Default)]
struct Preparer {
    out: Prepared,
    blocks: Vec<OpenBlock>,
    code: Option<CodeFence>,
    footer: Option<String>,
    last_ordered: Option<OrderedItem>,
}

/// Splits a line into its block quote prefix, its indentation width and the rest.
fn split_line(line: &str) -> (usize, usize, &str) {
    let bytes = line.as_bytes();
    let mut prefix = 0;
    loop {
        let mut i = prefix;
        while i < bytes.len() && i - prefix < 3 && bytes[i] == b' ' {
            i += 1;
        }
        if bytes.get(i) == Some(&b'>') {
            i += 1;
            if matches!(bytes.get(i), Some(b' ' | b'\t')) {
                i += 1;
            }
            prefix = i;
        } else {
            break;
        }
    }
    let mut indent = 0;
    let mut i = prefix;
    while let Some(&c) = bytes.get(i) {
        match c {
            b' ' => indent += 1,
            b'\t' => indent += 4 - indent % 4,
            _ => break,
        }
        i += 1;
    }
    (prefix, indent, &line[i..])
}

fn count_run(text: &str, c: char) -> usize {
    text.chars().take_while(|&x| x == c).count()
}

fn roman_value(text: &str) -> u32 {
    let digit = |c: char| match c.to_ascii_lowercase() {
        'i' => 1,
        'v' => 5,
        'x' => 10,
        _ => 0,
    };
    let values: Vec<u32> = text.chars().map(digit).collect();
    let mut total = 0;
    for (i, &value) in values.iter().enumerate() {
        if values.get(i + 1).is_some_and(|&next| next > value) {
            total -= value as i64;
        } else {
            total += value as i64;
        }
    }
    total.max(0) as u32
}

impl Preparer {
    fn push_marker(&mut self, prefix: &str, marker: Marker) {
        let index = self.out.markers.len();
        self.out.markers.push(marker);
        self.out.source.push_str(prefix);
        self.out.source.push_str(MARKER_START);
        self.out.source.push_str(&index.to_string());
        self.out.source.push_str(MARKER_END);
        self.out.source.push('\n');
    }

    fn close_code_fence(&mut self) {
        if let Some(code) = self.code.take() {
            let fence: String = std::iter::repeat_n(code.fence, code.count).collect();
            self.out.source.push_str(&code.prefix);
            self.out.source.push_str(&fence);
            self.out.source.push('\n');
        }
    }

    /// Closes what is open inside the block at `index`, keeping that block open.
    fn close_inside(&mut self, index: usize) {
        if self.code.as_ref().is_some_and(|code| code.open_blocks > index) {
            self.close_code_fence();
        }
        self.close_footer();
        while self.blocks.len() > index + 1 {
            let block = self.blocks.pop().expect("checked length");
            let marker = match block.kind {
                BlockKind::Container => Marker::ContainerClose,
                BlockKind::Figure => Marker::FigureClose,
            };
            self.push_marker(&block.prefix, marker);
        }
    }

    fn close_footer(&mut self) {
        if let Some(prefix) = self.footer.take() {
            self.push_marker(&prefix, Marker::FooterClose);
        }
    }

    /// The open block a fence line of `count` characters closes: Markdig continues blocks from
    /// the outermost, so the first one whose fence is no longer than this one closes.
    fn closed_block(&self, kind: BlockKind, count: usize) -> Option<usize> {
        self.blocks
            .iter()
            .position(|block| block.kind == kind && block.count <= count)
    }

    fn line(&mut self, line: &str, ending: &str) {
        let (prefix_len, indent, content) = split_line(line);
        let prefix = &line[..prefix_len];
        let indentation = &line[prefix_len..line.len() - content.len()];
        let is_blank = content.trim().is_empty();

        if !is_blank && !looks_like_ordered_item(content) && self.last_ordered.is_some_and(|item| indent <= item.indent)
        {
            self.last_ordered = None;
        }

        if indent <= 3 {
            for (fence, kind) in [(':', BlockKind::Container), ('^', BlockKind::Figure)] {
                let count = count_run(content, fence);
                if count >= 3 {
                    let rest = &content[count * fence.len_utf8()..];
                    let closes = match kind {
                        BlockKind::Container => rest.trim().is_empty(),
                        BlockKind::Figure => true,
                    };
                    if let Some(index) = self.closed_block(kind, count).filter(|_| closes) {
                        self.close_inside(index);
                        let block = self.blocks.pop().expect("closed block exists");
                        let caption = rest.trim();
                        if kind == BlockKind::Figure && !caption.is_empty() {
                            self.push_marker(&block.prefix, Marker::FigureCaption(caption.to_string()));
                        }
                        let marker = match kind {
                            BlockKind::Container => Marker::ContainerClose,
                            BlockKind::Figure => Marker::FigureClose,
                        };
                        self.push_marker(&block.prefix, marker);
                        return;
                    }
                    if self.code.is_none() {
                        self.close_footer();
                        let open_prefix = format!("{prefix}{indentation}");
                        match kind {
                            BlockKind::Container => {
                                let (info, attributes) = parse_trailing_attributes(rest.trim());
                                let mut attributes = attributes.unwrap_or_default();
                                if let Some(class) = info.split_whitespace().next() {
                                    attributes.classes.push(class.to_string());
                                }
                                self.push_marker(&open_prefix, Marker::ContainerOpen(attributes));
                            }
                            BlockKind::Figure => {
                                self.push_marker(&open_prefix, Marker::FigureOpen);
                                let caption = rest.trim();
                                if !caption.is_empty() {
                                    self.push_marker(&open_prefix, Marker::FigureCaption(caption.to_string()));
                                }
                            }
                        }
                        self.blocks.push(OpenBlock {
                            kind,
                            count,
                            prefix: open_prefix,
                        });
                        return;
                    }
                }
            }
        }

        if let Some(code) = &self.code {
            let count = count_run(content, code.fence);
            if indent <= 3 && count >= code.count && content[count..].trim().is_empty() {
                self.code = None;
            }
            self.push_line(line, ending);
            return;
        }

        if indent <= 3 {
            for fence in ['`', '~'] {
                let count = count_run(content, fence);
                if count >= 3 && !(fence == '`' && content[count..].contains('`')) {
                    self.close_footer();
                    self.code = Some(CodeFence {
                        fence,
                        count,
                        prefix: format!("{prefix}{indentation}"),
                        open_blocks: self.blocks.len(),
                    });
                    self.push_line(line, ending);
                    return;
                }
            }
        }

        if indent <= 3 && content.starts_with("^^") && !content.starts_with("^^^") {
            if self.footer.is_none() {
                let footer_prefix = format!("{prefix}{indentation}");
                self.push_marker(&footer_prefix, Marker::FooterOpen);
                self.footer = Some(footer_prefix);
            }
            let rest = &content[2..];
            let rest = rest.strip_prefix([' ', '\t']).unwrap_or(rest);
            self.out.source.push_str(prefix);
            self.out.source.push_str(indentation);
            self.out.source.push_str(rest);
            self.out.source.push_str(ending);
            return;
        }
        self.close_footer();

        if indent <= 3
            && let Some((label, text)) = parse_abbreviation(content)
        {
            self.out.abbreviations.retain(|(existing, _)| *existing != label);
            self.out.abbreviations.push((label, text));
            return;
        }

        if let Some(item) = self.ordered_item(content, indent) {
            let (marker_len, style, delimiter) = item;
            let start = self.out.source.len() + line.len() - content.len();
            let digit = if style.start == 1 { '1' } else { '2' };
            let mut number: String = std::iter::repeat_n('0', marker_len - 1).collect();
            number.push(digit);
            self.out.list_items.insert(start, style);
            self.out.source.push_str(&line[..line.len() - content.len()]);
            self.out.source.push_str(&number);
            self.out.source.push(delimiter);
            self.out.source.push_str(&content[marker_len + 1..]);
            self.out.source.push_str(ending);
            return;
        }

        if indent <= 3 && definition_marker_is_text(content, indent) {
            let colon = self.out.source.len() + line.len() - content.len();
            self.out.source.push_str(&line[..line.len() - content.len()]);
            self.out.inserted_escapes.insert(colon);
            self.out.source.push('\\');
            self.out.source.push_str(content);
            self.out.source.push_str(ending);
            return;
        }

        self.push_line(line, ending);
    }

    /// A lettered or roman list item: its marker length without the delimiter, its style and the
    /// delimiter to write, which alternates when the list type changes so that pulldown-cmark
    /// starts a new list as Markdig does.
    fn ordered_item(&mut self, content: &str, indent: usize) -> Option<(usize, ListStyle, char)> {
        let previous = self.last_ordered.filter(|item| item.indent == indent);
        let digits = content.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            let delimiter = content[digits..].chars().next().filter(|c| matches!(c, '.' | ')'))?;
            let after = content[digits + 1..].chars().next();
            if after.is_some_and(|c| c != ' ' && c != '\t') {
                return None;
            }
            self.last_ordered = Some(OrderedItem {
                indent,
                kind: '1',
                delimiter,
            });
            return None;
        }
        if indent > 3 && previous.is_none() {
            return None;
        }

        let first = content.chars().next().filter(char::is_ascii_alphabetic)?;
        let pending = previous.map(|item| item.kind);
        let is_roman_lower = matches!(first, 'i' | 'v' | 'x');
        let is_roman_upper = matches!(first, 'I' | 'V' | 'X');
        let (len, style) = if (is_roman_lower || is_roman_upper) && matches!(pending, None | Some('i' | 'I')) {
            let len = content
                .chars()
                .take_while(|&c| {
                    if is_roman_lower {
                        matches!(c, 'i' | 'v' | 'x')
                    } else {
                        matches!(c, 'I' | 'V' | 'X')
                    }
                })
                .count();
            let kind = if is_roman_lower { 'i' } else { 'I' };
            (
                len,
                ListStyle {
                    kind,
                    start: roman_value(&content[..len]),
                },
            )
        } else {
            let kind = if first.is_ascii_uppercase() { 'A' } else { 'a' };
            (
                1,
                ListStyle {
                    kind,
                    start: (first.to_ascii_lowercase() as u32) - ('a' as u32) + 1,
                },
            )
        };
        let delimiter = content[len..].chars().next().filter(|c| matches!(c, '.' | ')'))?;
        let after = content[len + 1..].chars().next();
        if after.is_some_and(|c| c != ' ' && c != '\t') {
            return None;
        }
        let written = match previous {
            Some(item) if item.kind != style.kind && item.delimiter == delimiter => {
                if delimiter == '.' {
                    ')'
                } else {
                    '.'
                }
            }
            Some(item) if item.kind == style.kind => item.delimiter,
            _ => delimiter,
        };
        self.last_ordered = Some(OrderedItem {
            indent,
            kind: style.kind,
            delimiter: written,
        });
        Some((len, style, written))
    }

    fn push_line(&mut self, line: &str, ending: &str) {
        self.out.source.push_str(line);
        self.out.source.push_str(ending);
    }
}

/// Markdig reads a `:` line as a definition only when the text after it starts at the fifth
/// column or later; pulldown-cmark reads any `:` line after a paragraph as one.
fn definition_marker_is_text(content: &str, indent: usize) -> bool {
    let Some(rest) = content.strip_prefix(':') else {
        return false;
    };
    let mut column = indent + 1;
    for c in rest.chars() {
        match c {
            ' ' => column += 1,
            '\t' => column += 4 - column % 4,
            _ => break,
        }
    }
    column < 4
}

fn looks_like_ordered_item(content: &str) -> bool {
    let marker = content.chars().take_while(char::is_ascii_alphanumeric).count();
    (1..=9).contains(&marker)
        && content[marker..].starts_with(['.', ')'])
        && content[marker + 1..]
            .chars()
            .next()
            .is_none_or(|c| c == ' ' || c == '\t')
}

fn parse_abbreviation(content: &str) -> Option<(String, String)> {
    let rest = content.strip_prefix("*[")?;
    let mut depth = 0usize;
    let mut end = None;
    let mut escaped = false;
    for (i, c) in rest.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' if depth == 0 => {
                end = Some(i);
                break;
            }
            ']' => depth -= 1,
            _ => {}
        }
    }
    let end = end?;
    let label = rest[..end].trim();
    let text = rest[end + 1..].strip_prefix(':')?;
    if label.is_empty() {
        return None;
    }
    Some((label.to_string(), text.trim().to_string()))
}

pub(super) fn prepare(markdown: &str) -> Prepared {
    let mut preparer = Preparer::default();
    let mut lines = Vec::new();
    let mut rest = markdown;
    while !rest.is_empty() {
        let end = rest.find('\n').map_or(rest.len(), |i| i + 1);
        let (line, ending) = match rest[..end].strip_suffix('\n') {
            Some(line) => match line.strip_suffix('\r') {
                Some(line) => (line, "\r\n"),
                None => (line, "\n"),
            },
            None => (&rest[..end], "\n"),
        };
        lines.push((line, ending));
        rest = &rest[end..];
    }
    let texts: Vec<&str> = lines.iter().map(|(line, _)| *line).collect();
    let mut i = 0;
    while i < lines.len() {
        let (line, ending) = lines[i];
        if preparer.code.is_none() && line.trim_start().starts_with('+') {
            let indentation = &line[..line.len() - line.trim_start().len()];
            match grid_table::parse(&texts[i..]) {
                grid_table::Parsed::Table(table, used) => {
                    preparer.close_footer();
                    preparer.push_marker(indentation, Marker::GridTable(table));
                    i += used;
                    continue;
                }
                grid_table::Parsed::Invalid(used) => {
                    for &(line, ending) in &lines[i..i + used] {
                        let content = line.trim_start();
                        preparer.out.source.push_str(&line[..line.len() - content.len()]);
                        if content.starts_with('+') {
                            preparer.out.inserted_escapes.insert(preparer.out.source.len());
                            preparer.out.source.push('\\');
                        }
                        preparer.out.source.push_str(content);
                        preparer.out.source.push_str(ending);
                    }
                    i += used;
                    continue;
                }
                grid_table::Parsed::NotATable => {}
            }
        }
        preparer.line(line, ending);
        i += 1;
    }
    if !preparer.blocks.is_empty() {
        preparer.close_code_fence();
    }
    preparer.close_footer();
    while let Some(block) = preparer.blocks.pop() {
        let marker = match block.kind {
            BlockKind::Container => Marker::ContainerClose,
            BlockKind::Figure => Marker::FigureClose,
        };
        preparer.push_marker(&block.prefix, marker);
    }
    preparer.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_roman_values() {
        for (text, value) in [("i", 1), ("ii", 2), ("iv", 4), ("ix", 9), ("xiv", 14), ("XIV", 14)] {
            assert_eq!(roman_value(text), value, "{text}");
        }
    }

    #[test]
    fn replaces_container_fences_with_markers() {
        let prepared = prepare("::: note\ntext\n:::\n");
        assert_eq!(prepared.markers.len(), 2);
        assert!(!prepared.source.contains(":::"));
        assert!(prepared.source.contains("\ntext\n"));
    }

    #[test]
    fn keeps_fences_inside_code() {
        let prepared = prepare("```\n:::\n^^ x\n*[A]: b\na. c\n```\n");
        assert_eq!(prepared.source, "```\n:::\n^^ x\n*[A]: b\na. c\n```\n");
        assert!(prepared.markers.is_empty());
    }

    #[test]
    fn closes_code_fence_with_its_container() {
        let prepared = prepare(":::\n```\ncode\n:::\nafter\n");
        assert!(prepared.source.contains("code\n```\n"), "{}", prepared.source);
        assert!(prepared.source.ends_with("after\n"));
    }

    #[test]
    fn escapes_colon_lines_markdig_does_not_read_as_definitions() {
        assert!(definition_marker_is_text(":  two spaces", 0));
        assert!(definition_marker_is_text("::span:: text", 0));
        assert!(!definition_marker_is_text(":   three spaces", 0));
        assert!(!definition_marker_is_text(": indented", 3));
        assert!(!definition_marker_is_text(":\ttab", 0));
        assert!(!definition_marker_is_text("text", 0));
    }
}
