//! Markdig's inline extensions applied to pulldown-cmark's events: autolinks, emoji and smileys,
//! `==mark==`, `++insert++`, `""cite""`, `::span::`, SmartyPants and abbreviations, plus heading
//! identifiers. Text is scanned in the source, so that flanking rules see the characters around
//! a delimiter even when they belong to another event.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, LinkType, Tag, TagEnd};
use unicode_general_category::{GeneralCategory, get_general_category};

use super::ascii_table::TO_ASCII;
use super::attributes::{Attributes, escape_html, parse_attributes};
use super::emoji_table::{SHORTCODES, SMILEYS};
use super::media::media_html;

pub(super) struct Context<'s> {
    pub source: &'s str,
    pub inserted_escapes: &'s HashSet<usize>,
    pub abbreviations: &'s [(String, String)],
}

pub(super) struct Heading {
    pub raw: String,
    pub id: String,
}

fn is_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0C' | '\r')
        || (c as u32 > 127 && get_general_category(c) == GeneralCategory::SpaceSeparator)
}

fn is_punctuation(c: char) -> bool {
    if c == '\0' || c.is_ascii_punctuation() {
        return true;
    }
    c as u32 > 127
        && matches!(
            get_general_category(c),
            GeneralCategory::ConnectorPunctuation
                | GeneralCategory::DashPunctuation
                | GeneralCategory::OpenPunctuation
                | GeneralCategory::ClosePunctuation
                | GeneralCategory::InitialPunctuation
                | GeneralCategory::FinalPunctuation
                | GeneralCategory::OtherPunctuation
        )
}

fn is_whitespace_or_zero(c: char) -> bool {
    c == '\0' || is_whitespace(c)
}

/// Markdig's `CharHelper.CheckOpenCloseDelimiter`.
fn can_open_close(previous: char, next: char, within_word: bool) -> (bool, bool) {
    let previous_space = is_whitespace_or_zero(previous);
    let previous_punctuation = !is_whitespace(previous) && is_punctuation(previous);
    let next_space = is_whitespace_or_zero(next);
    let next_punctuation = !is_whitespace(next) && is_punctuation(next);
    let excepted = |c: char| matches!(c, '−' | '-' | '†' | '‡');
    let previous_excepted = previous_punctuation && excepted(previous);
    let next_excepted = next_punctuation && excepted(next);

    let mut can_open = !next_space && (!next_punctuation || next_excepted || previous_space || previous_punctuation);
    let mut can_close =
        !previous_space && (!previous_punctuation || previous_excepted || next_space || next_punctuation);
    if !within_word {
        let left = can_open;
        can_open = can_open && (!can_close || previous_punctuation);
        can_close = can_close && (!left || next_punctuation);
    }
    (can_open, can_close)
}

fn match_emoji(text: &str) -> Option<(usize, &'static str)> {
    let mut best: Option<(usize, &'static str)> = None;
    if let Some(end) = text.strip_prefix(':').and_then(|rest| rest.find(':')) {
        let shortcode = &text[..end + 2];
        if let Ok(i) = SHORTCODES.binary_search_by(|(key, _)| (*key).cmp(shortcode)) {
            best = Some((shortcode.len(), SHORTCODES[i].1));
        }
    }
    for &(smiley, emoji) in SMILEYS {
        if text.starts_with(smiley) && best.is_none_or(|(len, _)| smiley.len() > len) {
            best = Some((smiley.len(), emoji));
        }
    }
    best
}

/// The length of an HTML entity at the start of `text`, checking its syntax only.
fn entity_len(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('&')?;
    let body = if let Some(numeric) = rest.strip_prefix('#') {
        let (digits, radix_len) = match numeric.strip_prefix(['x', 'X']) {
            Some(hex) => (hex.chars().take_while(char::is_ascii_hexdigit).count(), 1),
            None => (numeric.chars().take_while(char::is_ascii_digit).count(), 0),
        };
        if digits == 0 {
            return None;
        }
        1 + radix_len + digits
    } else {
        let name = rest.chars().take_while(char::is_ascii_alphanumeric).count();
        if name == 0 || !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        name
    };
    rest[body..].starts_with(';').then_some(body + 2)
}

/// Markdig's `LinkHelper.IsValidDomain`.
fn is_valid_domain(link: &str, prefix_len: usize) -> bool {
    let mut segments = 1;
    let mut segment_has_chars = false;
    let mut last_underscore_segment: i64 = -1;
    for c in link[prefix_len.min(link.len())..].chars() {
        if c == '.' {
            if !segment_has_chars {
                return false;
            }
            segments += 1;
            segment_has_chars = false;
            continue;
        }
        if !c.is_ascii_alphanumeric() {
            if matches!(c, '/' | '?' | '#' | ':') {
                break;
            }
            if c == '_' {
                last_underscore_segment = segments;
            } else if c != '-' && (is_whitespace(c) || is_punctuation(c)) {
                return false;
            }
        }
        segment_has_chars = true;
    }
    segments != 1 && segment_has_chars && segments - last_underscore_segment >= 2
}

struct AutoLink {
    len: usize,
    url: String,
    text: String,
}

/// Markdig's `AutoLinkParser` for `http://`, `https://`, `ftp://`, `mailto:`, `tel:` and `www.`.
fn match_autolink(text: &str) -> Option<AutoLink> {
    let first = text.chars().next()?;
    let mut domain_offset = match first {
        'h' if text.starts_with("http://") => 7,
        'h' if text.starts_with("https://") => 8,
        'f' if text.starts_with("ftp://") => 6,
        'm' if text.starts_with("mailto:") => 0,
        't' if text.starts_with("tel:") => 4,
        'w' if text.starts_with("www.") => 4,
        _ => return None,
    };

    let mut open_parentheses = 0i32;
    let mut end = text.len();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '(' {
            open_parentheses += 1;
        }
        if c == ')' {
            open_parentheses -= 1;
            if open_parentheses < 0 {
                end = i;
                break;
            }
        }
        let is_end = |c: char| c == ' ' || c == '\t' || c.is_control() || c == '<';
        if is_end(c) || (c == '&' && entity_len(&text[i..]).is_some()) {
            end = i;
            break;
        }
        let next = chars.peek().map_or('\0', |&(_, c)| c);
        if matches!(c, '?' | '!' | '.' | ',' | ':' | '*' | '_' | '~') && (next == '\0' || is_end(next)) {
            end = i;
            break;
        }
    }
    if open_parentheses > 0 {
        return None;
    }
    let link = &text[..end];

    match first {
        'h' if link.eq_ignore_ascii_case("http://") || link.eq_ignore_ascii_case("https://") => return None,
        'f' if link.eq_ignore_ascii_case("ftp://") => return None,
        't' if link.len() <= 4 => return None,
        'm' => match link.find('@') {
            Some(at) if at != 7 => domain_offset = at + 1,
            _ => return None,
        },
        _ => {}
    }
    if first != 't' && !is_valid_domain(link, domain_offset) {
        return None;
    }
    let shown = match first {
        'm' => &link[7..],
        't' => &link[4..],
        _ => link,
    };
    Some(AutoLink {
        len: end,
        url: if first == 'w' {
            format!("http://{link}")
        } else {
            link.to_string()
        },
        text: shown.to_string(),
    })
}

/// Markdig's `LinkHelper.Urilize` with only ASCII allowed, as its auto identifiers use it.
pub(super) fn urilize(text: &str) -> String {
    let reserved = |c: char| matches!(c, '_' | '-' | '.');
    let mut id = String::new();
    let mut has_letter = false;
    let mut previous_is_space = false;
    for original in text.encode_utf16() {
        let original = char::from_u32(original as u32).unwrap_or('\u{FFFD}');
        let normalized = if original as u32 >= 160 {
            TO_ASCII
                .binary_search_by(|(c, _)| c.cmp(&original))
                .ok()
                .map(|i| TO_ASCII[i].1)
        } else {
            None
        };
        let mut buffer = [0u8; 4];
        let chars = normalized.unwrap_or_else(|| original.encode_utf8(&mut buffer));
        for c in chars.chars() {
            if c.is_alphabetic() {
                if !c.is_ascii() || c < ' ' {
                    continue;
                }
                id.push(c.to_ascii_lowercase());
                has_letter = true;
                previous_is_space = false;
            } else if has_letter {
                if reserved(c) {
                    if previous_is_space {
                        id.pop();
                    }
                    if !id.ends_with(c) {
                        id.push(c);
                    }
                    previous_is_space = false;
                } else if c.is_ascii_digit() {
                    id.push(c);
                    previous_is_space = false;
                } else if !previous_is_space && is_whitespace(c) {
                    if !id.ends_with(reserved) {
                        id.push('-');
                    }
                    previous_is_space = true;
                }
            }
        }
    }
    while id.ends_with(reserved) {
        id.pop();
    }
    id
}

/// Markdig's literal text runs stop at characters some inline parser starts on; an
/// abbreviation can end right before one of them.
fn ends_literal_run(c: char) -> bool {
    matches!(
        c,
        '*' | '_'
            | '~'
            | '^'
            | '+'
            | '='
            | '"'
            | ':'
            | '\''
            | '<'
            | '>'
            | '.'
            | '-'
            | '`'
            | '['
            | ']'
            | '!'
            | '\\'
            | '&'
            | '$'
            | '|'
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuoteKind {
    Single,
    Double,
    Angle,
}

enum Piece<'a> {
    Event(Event<'a>),
    Text(String),
    Html(String),
    Delimiter(Delimiter),
    Quote {
        kind: QuoteKind,
        left: bool,
        literal: &'static str,
        matched: bool,
    },
}

struct Delimiter {
    c: char,
    count: usize,
    can_open: bool,
    can_close: bool,
    active: bool,
    opened: Vec<&'static str>,
    closed: Vec<&'static str>,
    attributes: Option<Attributes>,
    opener_attributes: Option<Attributes>,
}

fn delimiter_tag(c: char) -> &'static str {
    match c {
        '=' => "mark",
        '+' => "ins",
        '"' => "cite",
        _ => "span",
    }
}

/// CommonMark's emphasis processing for Markdig's two-character delimiters.
fn process_delimiters(pieces: &mut [Piece], indices: &[usize]) {
    let delimiter = |pieces: &[Piece], i: usize| match &pieces[i] {
        Piece::Delimiter(d) => (d.c, d.count, d.can_open, d.can_close, d.active),
        _ => unreachable!("indices point at delimiters"),
    };
    for (closer_index, &closer) in indices.iter().enumerate() {
        loop {
            let (c, count, closer_can_open, can_close, active) = delimiter(pieces, closer);
            if !active || !can_close || count < 2 {
                break;
            }
            let opener = indices[..closer_index].iter().rposition(|&i| {
                let (oc, ocount, can_open, opener_can_close, oactive) = delimiter(pieces, i);
                let odd = (closer_can_open || opener_can_close)
                    && ocount != count
                    && (ocount + count) % 3 == 0
                    && (ocount % 3 != 0 || count % 3 != 0);
                oactive && oc == c && can_open && ocount >= 2 && !odd
            });
            let Some(opener_index) = opener else { break };
            let opener = indices[opener_index];
            let tag = delimiter_tag(c);
            for &between in &indices[opener_index + 1..closer_index] {
                if let Piece::Delimiter(d) = &mut pieces[between] {
                    d.active = false;
                }
            }
            let attributes = match &mut pieces[closer] {
                Piece::Delimiter(d) => {
                    d.count -= 2;
                    d.closed.push(tag);
                    if d.count < 2 {
                        d.active = false;
                    }
                    if d.closed.len() == 1 { d.attributes.take() } else { None }
                }
                _ => unreachable!(),
            };
            if let Piece::Delimiter(d) = &mut pieces[opener] {
                d.count -= 2;
                d.opened.push(tag);
                if d.count < 2 {
                    d.active = false;
                }
                if let Some(attributes) = attributes {
                    d.opener_attributes = Some(attributes);
                }
            }
        }
    }
}

/// Pairs SmartyPants quotes as Markdig does at the end of a block; unpaired quotes stay literal.
fn process_quotes(pieces: &mut [Piece]) {
    let mut openers: Vec<(QuoteKind, usize)> = Vec::new();
    for i in 0..pieces.len() {
        let Piece::Quote { kind, left, .. } = pieces[i] else {
            continue;
        };
        if left {
            openers.push((kind, i));
            continue;
        }
        while let Some((opener_kind, opener)) = openers.pop() {
            if opener_kind == kind {
                for index in [opener, i] {
                    if let Piece::Quote { matched, .. } = &mut pieces[index] {
                        *matched = true;
                    }
                }
                break;
            }
        }
    }
}

fn quote_text(kind: QuoteKind, left: bool) -> (&'static str, &'static str) {
    match (kind, left) {
        (QuoteKind::Single, true) => ("‘", "&lsquo;"),
        (QuoteKind::Single, false) => ("’", "&rsquo;"),
        (QuoteKind::Double, true) => ("“", "&ldquo;"),
        (QuoteKind::Double, false) => ("”", "&rdquo;"),
        (QuoteKind::Angle, true) => ("«", "&laquo;"),
        (QuoteKind::Angle, false) => ("»", "&raquo;"),
    }
}

struct Scanner<'c, 'a> {
    ctx: &'c Context<'a>,
    pieces: Vec<Piece<'a>>,
    literal: String,
    frames: Vec<Vec<usize>>,
    link_depth: usize,
    image_depth: usize,
    html_link_open: bool,
    run_start: usize,
    element_attributes: HashMap<usize, Attributes>,
    block_attributes: Option<Attributes>,
}

impl<'c, 'a> Scanner<'c, 'a> {
    /// Attaches `{...}` attributes as Markdig does: to the element that ends right before them,
    /// otherwise to the paragraph or heading.
    fn attach_attributes(&mut self, attributes: Attributes) {
        if self.literal.is_empty() {
            match self.pieces.last_mut() {
                Some(Piece::Delimiter(d)) => {
                    d.attributes.get_or_insert_with(Attributes::default).merge(attributes);
                    return;
                }
                Some(Piece::Event(Event::Code(_))) => {
                    let index = self.pieces.len() - 1;
                    self.element_attributes.entry(index).or_default().merge(attributes);
                    return;
                }
                Some(Piece::Event(Event::End(_))) => {
                    let mut depth = 0usize;
                    for index in (0..self.pieces.len()).rev() {
                        match &self.pieces[index] {
                            Piece::Event(Event::End(_)) => depth += 1,
                            Piece::Event(Event::Start(_)) => {
                                depth -= 1;
                                if depth == 0 {
                                    self.element_attributes.entry(index).or_default().merge(attributes);
                                    return;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        self.block_attributes
            .get_or_insert_with(Attributes::default)
            .merge(attributes);
    }

    fn flush(&mut self) {
        if !self.literal.is_empty() {
            self.pieces.push(Piece::Text(std::mem::take(&mut self.literal)));
        }
    }

    fn push(&mut self, piece: Piece<'a>) {
        self.flush();
        self.pieces.push(piece);
    }

    fn char_before(&self, pos: usize) -> char {
        let mut pos = pos;
        if pos > 0 && self.ctx.inserted_escapes.contains(&(pos - 1)) {
            pos -= 1;
        }
        self.ctx.source[..pos].chars().next_back().unwrap_or('\0')
    }

    fn char_at(&self, pos: usize) -> char {
        self.ctx.source[pos..].chars().next().unwrap_or('\0')
    }

    fn is_escaped(&self, pos: usize) -> bool {
        pos > 0 && self.ctx.source.as_bytes()[pos - 1] == b'\\' && !self.ctx.inserted_escapes.contains(&(pos - 1))
    }

    fn scan_text(&mut self, range: Range<usize>) {
        let source = self.ctx.source;
        let text = &source[range.clone()];
        let mut i = 0;
        while i < text.len() {
            let pos = range.start + i;
            let rest = &text[i..];
            let c = rest.chars().next().expect("not at end");
            if i == 0 && self.is_escaped(pos) {
                self.literal.push(c);
                i += c.len_utf8();
                continue;
            }
            let previous = self.char_before(pos);

            if c == '{'
                && let Some((attributes, len)) = parse_attributes(rest)
            {
                self.attach_attributes(attributes);
                i += len;
                continue;
            }

            if self.link_depth == 0
                && !self.html_link_open
                && matches!(c, 'h' | 'f' | 'm' | 't' | 'w')
                && (is_whitespace_or_zero(previous) || matches!(previous, '*' | '_' | '~' | '('))
                && let Some(link) = match_autolink(rest)
            {
                let url: CowStr<'a> = link.url.into();
                self.push(Piece::Event(Event::Start(Tag::Link {
                    link_type: LinkType::Autolink,
                    dest_url: url,
                    title: "".into(),
                    id: "".into(),
                })));
                self.push(Piece::Text(link.text));
                self.push(Piece::Event(Event::End(TagEnd::Link)));
                i += link.len;
                continue;
            }

            if is_whitespace_or_zero(previous)
                && let Some((len, emoji)) = match_emoji(rest)
            {
                self.literal.push_str(emoji);
                i += len;
                continue;
            }

            if (is_whitespace(previous) || pos == self.run_start)
                && let Some((len, index)) = self.match_abbreviation(rest, pos)
            {
                let (label, title) = &self.ctx.abbreviations[index];
                self.push(Piece::Html(format!("<abbr title=\"{}\">", escape_html(title))));
                self.push(Piece::Text(label.clone()));
                self.push(Piece::Html("</abbr>".to_string()));
                i += len;
                continue;
            }

            if matches!(c, '=' | '+' | ':' | '"') {
                let count = rest.chars().take_while(|&x| x == c).count();
                if count >= 2 {
                    let next = self.char_at(pos + count);
                    let (can_open, can_close) = can_open_close(previous, next, c != '"');
                    if can_open || can_close {
                        self.push(Piece::Delimiter(Delimiter {
                            c,
                            count,
                            can_open,
                            can_close,
                            active: true,
                            opened: Vec::new(),
                            closed: Vec::new(),
                            attributes: None,
                            opener_attributes: None,
                        }));
                        let index = self.pieces.len() - 1;
                        self.frames.last_mut().expect("root frame").push(index);
                        i += count;
                        continue;
                    }
                    for _ in 0..count {
                        self.literal.push(c);
                    }
                    i += count;
                    continue;
                }
            }

            if let Some(len) = self.match_smarty(rest, pos, previous) {
                i += len;
                continue;
            }

            self.literal.push(c);
            i += c.len_utf8();
        }
    }

    fn match_abbreviation(&self, rest: &str, pos: usize) -> Option<(usize, usize)> {
        let (index, len) = self
            .ctx
            .abbreviations
            .iter()
            .enumerate()
            .filter(|(_, (label, _))| rest.starts_with(label.as_str()))
            .map(|(index, (label, _))| (index, label.len()))
            .max_by_key(|&(_, len)| len)?;
        let mut after = pos + len;
        loop {
            let c = self.char_at(after);
            if c == '\0' || is_whitespace(c) {
                break;
            }
            if !c.is_ascii_punctuation() {
                return None;
            }
            if ends_literal_run(c) {
                break;
            }
            after += 1;
        }
        Some((len, index))
    }

    fn match_smarty(&mut self, rest: &str, pos: usize, previous: char) -> Option<usize> {
        let (len, kind) = if rest.starts_with("''") {
            (2, Some(QuoteKind::Double))
        } else if rest.starts_with('\'') {
            (1, Some(QuoteKind::Single))
        } else if rest.starts_with('"') {
            (1, Some(QuoteKind::Double))
        } else if rest.starts_with("<<") || rest.starts_with(">>") {
            (2, Some(QuoteKind::Angle))
        } else if rest.starts_with("...") {
            (3, None)
        } else if rest.starts_with("---") {
            self.literal.push('—');
            return Some(3);
        } else if rest.starts_with("--") {
            self.literal.push('–');
            return Some(2);
        } else {
            return None;
        };
        let (can_open, can_close) = can_open_close(previous, self.char_at(pos + len), false);
        let literal = &rest[..len];
        match kind {
            None => {
                if can_open || !can_close {
                    return None;
                }
                self.literal.push('…');
            }
            Some(QuoteKind::Angle) => {
                let left = rest.starts_with('<');
                let valid = if left {
                    can_open && !can_close
                } else {
                    can_close && !can_open
                };
                if !valid {
                    return None;
                }
                self.push_quote(QuoteKind::Angle, left, literal);
            }
            Some(kind) => {
                let left = match (can_open, can_close) {
                    (true, false) => true,
                    (false, true) => false,
                    _ => return None,
                };
                self.push_quote(kind, left, literal);
            }
        }
        Some(len)
    }

    fn push_quote(&mut self, kind: QuoteKind, left: bool, literal: &str) {
        let literal = match literal {
            "'" => "'",
            "''" => "''",
            "\"" => "\"",
            "<<" => "<<",
            _ => ">>",
        };
        self.push(Piece::Quote {
            kind,
            left,
            literal,
            matched: false,
        });
    }

    fn end_frame(&mut self) {
        if let Some(indices) = self.frames.pop() {
            process_delimiters(&mut self.pieces, &indices);
        }
    }
}

pub(super) fn is_inline_tag(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Emphasis
            | Tag::Strong
            | Tag::Strikethrough
            | Tag::Superscript
            | Tag::Subscript
            | Tag::Link { .. }
            | Tag::Image { .. }
    )
}

pub(super) fn is_inline_event(event: &Event) -> bool {
    match event {
        Event::Text(_)
        | Event::Code(_)
        | Event::InlineMath(_)
        | Event::DisplayMath(_)
        | Event::InlineHtml(_)
        | Event::FootnoteReference(_)
        | Event::SoftBreak
        | Event::HardBreak
        | Event::TaskListMarker(_) => true,
        Event::Start(tag) => is_inline_tag(tag),
        Event::End(tag) => matches!(
            tag,
            TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Superscript
                | TagEnd::Subscript
                | TagEnd::Link
                | TagEnd::Image
        ),
        _ => false,
    }
}

/// Applies the inline extensions to one run of inline events. Returns the new events and the
/// text Markdig's heading identifiers are made from.
fn transform_run<'a>(
    ctx: &Context<'a>,
    run: Vec<(Event<'a>, Range<usize>)>,
) -> (Vec<Event<'a>>, String, Option<Attributes>) {
    let mut scanner = Scanner {
        ctx,
        pieces: Vec::new(),
        literal: String::new(),
        frames: vec![Vec::new()],
        link_depth: 0,
        image_depth: 0,
        html_link_open: false,
        run_start: run.first().map_or(0, |(_, range)| range.start),
        element_attributes: HashMap::new(),
        block_attributes: None,
    };
    let mut pending: Option<Range<usize>> = None;

    for (event, range) in run {
        if let Event::Text(text) = &event
            && scanner.image_depth == 0
            && ctx.source.get(range.clone()) == Some(text.as_ref())
        {
            let merged = match pending.take() {
                Some(previous) if previous.end == range.start => previous.start..range.end,
                Some(previous) => {
                    scanner.scan_text(previous);
                    range
                }
                None => range,
            };
            pending = Some(merged);
            continue;
        }
        if let Some(previous) = pending.take() {
            scanner.scan_text(previous);
        }
        match &event {
            Event::Text(text) => {
                scanner.literal.push_str(text);
                continue;
            }
            Event::Start(Tag::Link { .. }) => scanner.link_depth += 1,
            Event::End(TagEnd::Link) => scanner.link_depth -= 1,
            Event::Start(Tag::Image { .. }) => scanner.image_depth += 1,
            Event::End(TagEnd::Image) => scanner.image_depth -= 1,
            Event::InlineHtml(html) => {
                let lower = html.to_ascii_lowercase();
                if lower.starts_with("</a") {
                    scanner.html_link_open = false;
                } else if lower.starts_with("<a") {
                    scanner.html_link_open = true;
                }
            }
            _ => {}
        }
        let starts = matches!(event, Event::Start(_));
        let ends = matches!(event, Event::End(_));
        if ends {
            scanner.end_frame();
        }
        scanner.push(Piece::Event(event));
        if starts {
            scanner.frames.push(Vec::new());
        }
    }
    if let Some(previous) = pending.take() {
        scanner.scan_text(previous);
    }
    scanner.flush();
    while !scanner.frames.is_empty() {
        scanner.end_frame();
    }
    process_quotes(&mut scanner.pieces);

    let mut emitter = Emitter {
        out: Vec::new(),
        text: String::new(),
        plain: String::new(),
    };
    let mut pieces = scanner.pieces.into_iter().enumerate();
    while let Some((index, piece)) = pieces.next() {
        match piece {
            Piece::Text(t) => emitter.push_text(&t, &t),
            Piece::Quote {
                kind,
                left,
                literal,
                matched,
            } => {
                if matched {
                    let (c, entity) = quote_text(kind, left);
                    emitter.push_text(c, entity);
                } else {
                    emitter.push_text(literal, literal);
                }
            }
            Piece::Delimiter(d) => {
                let remaining: String = std::iter::repeat_n(d.c, d.count).collect();
                for tag in &d.closed {
                    emitter.push_html(format!("</{tag}>"));
                }
                emitter.push_text(&remaining, &remaining);
                for (i, tag) in d.opened.iter().rev().enumerate() {
                    let attributes = match (&d.opener_attributes, i == d.opened.len() - 1) {
                        (Some(attributes), true) => attributes.to_html(),
                        _ => String::new(),
                    };
                    emitter.push_html(format!("<{tag}{attributes}>"));
                }
            }
            Piece::Html(html) => emitter.push_html(html),
            Piece::Event(event) => {
                if let Event::Start(Tag::Image { dest_url, .. }) = &event
                    && let Some(html) = media_html(dest_url, scanner.element_attributes.get(&index))
                {
                    for (_, piece) in pieces.by_ref() {
                        if matches!(piece, Piece::Event(Event::End(TagEnd::Image))) {
                            break;
                        }
                    }
                    emitter.push_html(html);
                    continue;
                }
                if let Event::Code(code) | Event::InlineMath(code) | Event::DisplayMath(code) = &event {
                    emitter.plain.push_str(code);
                }
                match scanner.element_attributes.remove(&index) {
                    Some(attributes) => emitter.push_with_attributes(event, &attributes, &mut pieces),
                    None => emitter.push_event(event),
                }
            }
        }
    }
    emitter.flush();
    (emitter.out, emitter.plain, scanner.block_attributes)
}

enum RunEnd {
    Plain,
    ParagraphWithAttributes,
    AttributesForNextBlock(Attributes),
}

struct Emitter<'a> {
    out: Vec<Event<'a>>,
    text: String,
    plain: String,
}

fn escape_href(url: &str) -> String {
    let mut escaped = String::new();
    pulldown_cmark_escape::escape_href(&mut escaped, url).expect("writing to a string");
    escaped
}

impl<'a> Emitter<'a> {
    fn flush(&mut self) {
        if !self.text.is_empty() {
            self.out.push(Event::Text(std::mem::take(&mut self.text).into()));
        }
    }

    fn push_text(&mut self, text: &str, plain: &str) {
        self.text.push_str(text);
        self.plain.push_str(plain);
    }

    fn push_html(&mut self, html: String) {
        self.flush();
        self.out.push(Event::InlineHtml(html.into()));
    }

    fn push_event(&mut self, event: Event<'a>) {
        self.flush();
        if let Event::Text(text) = &event {
            self.plain.push_str(text);
        }
        self.out.push(event);
    }

    /// Writes the start of an element that has generic attributes, which pulldown-cmark cannot
    /// render, as HTML in Markdig's attribute order.
    fn push_with_attributes(
        &mut self,
        event: Event<'a>,
        attributes: &Attributes,
        pieces: &mut impl Iterator<Item = (usize, Piece<'a>)>,
    ) {
        let attributes = attributes.to_html();
        let html = match &event {
            Event::Code(code) => format!("<code{attributes}>{}</code>", escape_html(code)),
            Event::Start(Tag::Link { dest_url, title, .. }) => {
                let title = match title.is_empty() {
                    true => String::new(),
                    false => format!(" title=\"{}\"", escape_html(title)),
                };
                format!("<a href=\"{}\"{attributes}{title}>", escape_href(dest_url))
            }
            Event::Start(Tag::Image { dest_url, title, .. }) => {
                let mut alt = String::new();
                for (_, piece) in pieces.by_ref() {
                    match piece {
                        Piece::Event(Event::End(TagEnd::Image)) => break,
                        Piece::Text(text) => alt.push_str(&text),
                        Piece::Event(Event::Text(text) | Event::Code(text)) => alt.push_str(&text),
                        _ => {}
                    }
                }
                self.plain.push_str(&alt);
                let title = match title.is_empty() {
                    true => String::new(),
                    false => format!(" title=\"{}\"", escape_html(title)),
                };
                format!(
                    "<img src=\"{}\" alt=\"{}\"{attributes}{title} />",
                    escape_href(dest_url),
                    escape_html(&alt)
                )
            }
            Event::Start(Tag::Emphasis) => format!("<em{attributes}>"),
            Event::Start(Tag::Strong) => format!("<strong{attributes}>"),
            Event::Start(Tag::Strikethrough) => format!("<del{attributes}>"),
            Event::Start(Tag::Superscript) => format!("<sup{attributes}>"),
            Event::Start(Tag::Subscript) => format!("<sub{attributes}>"),
            _ => {
                self.push_event(event);
                return;
            }
        };
        self.push_html(html);
    }
}

fn normalize_label(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Applies the inline extensions to every run of inline events and gives headings Markdig's
/// identifiers. Returns the events and the headings, for links to them.
pub(super) fn transform<'a>(
    ctx: &Context<'a>,
    events: Vec<(Event<'a>, Range<usize>)>,
) -> (Vec<(Event<'a>, Range<usize>)>, Vec<Heading>) {
    let mut out: Vec<(Event<'a>, Range<usize>)> = Vec::with_capacity(events.len());
    let mut headings = Vec::new();
    let mut identifiers: HashSet<String> = HashSet::new();
    let mut run: Vec<(Event<'a>, Range<usize>)> = Vec::new();
    let mut block_start: Option<usize> = None;
    let mut close_paragraph_as_html = false;
    let mut skip_paragraph_end = false;
    let mut next_block_attributes: Option<Attributes> = None;
    let mut in_code = false;

    let mut finish_run = |run: &mut Vec<(Event<'a>, Range<usize>)>,
                          out: &mut Vec<(Event<'a>, Range<usize>)>,
                          block_start: Option<usize>|
     -> RunEnd {
        let range = match (run.first(), run.last()) {
            (Some((_, first)), Some((_, last))) => first.start..last.end,
            _ => 0..0,
        };
        let (events, plain, attributes) = transform_run(ctx, std::mem::take(run));
        let only_attributes = attributes.is_some()
            && events
                .iter()
                .all(|event| matches!(event, Event::Text(text) if text.trim().is_empty()));
        if only_attributes
            && let Some(index) = block_start
            && matches!(out[index].0, Event::Start(Tag::Paragraph))
        {
            out.truncate(index);
            return RunEnd::AttributesForNextBlock(attributes.expect("checked"));
        }
        let mut paragraph_has_attributes = false;
        if let Some(index) = block_start {
            match &mut out[index].0 {
                Event::Start(Tag::Heading { id, classes, attrs, .. }) => {
                    if let Some(attributes) = attributes {
                        if let Some(explicit) = attributes.id {
                            *id = Some(explicit.into());
                        }
                        classes.extend(attributes.classes.into_iter().map(CowStr::from));
                        attrs.extend(
                            attributes
                                .properties
                                .into_iter()
                                .map(|(name, value)| (CowStr::from(name), value.map(CowStr::from))),
                        );
                    }
                    let raw = ctx.source.get(range.clone()).unwrap_or_default();
                    let identifier = match id {
                        Some(explicit) => explicit.to_string(),
                        None => {
                            let base = urilize(&plain);
                            let base = if base.is_empty() { "section".to_string() } else { base };
                            let mut identifier = base.clone();
                            let mut n = 0;
                            while !identifiers.insert(identifier.clone()) {
                                n += 1;
                                identifier = format!("{base}-{n}");
                            }
                            *id = Some(identifier.clone().into());
                            identifier
                        }
                    };
                    headings.push(Heading {
                        raw: normalize_label(raw),
                        id: identifier,
                    });
                }
                Event::Start(Tag::Paragraph) => {
                    if let Some(attributes) = attributes {
                        out[index].0 = Event::Html(format!("<p{}>", attributes.to_html()).into());
                        paragraph_has_attributes = true;
                    }
                }
                _ => {}
            }
        }
        out.extend(events.into_iter().map(|event| (event, range.clone())));
        if paragraph_has_attributes {
            RunEnd::ParagraphWithAttributes
        } else {
            RunEnd::Plain
        }
    };

    for (event, range) in events {
        match &event {
            Event::Start(Tag::CodeBlock(_)) => in_code = true,
            Event::End(TagEnd::CodeBlock) => in_code = false,
            _ => {}
        }
        if !in_code && is_inline_event(&event) {
            run.push((event, range));
            continue;
        }
        if !run.is_empty() || matches!(event, Event::End(TagEnd::Heading(_) | TagEnd::Paragraph)) {
            match finish_run(&mut run, &mut out, block_start) {
                RunEnd::Plain => {}
                RunEnd::ParagraphWithAttributes => close_paragraph_as_html = true,
                RunEnd::AttributesForNextBlock(attributes) => {
                    next_block_attributes = Some(attributes);
                    skip_paragraph_end = true;
                }
            }
        }
        match &event {
            Event::Start(Tag::Heading { .. } | Tag::Paragraph) => block_start = Some(out.len()),
            Event::Start(_) | Event::End(_) => block_start = None,
            _ => {}
        }
        if matches!(event, Event::End(TagEnd::Paragraph)) {
            if skip_paragraph_end {
                skip_paragraph_end = false;
                continue;
            }
            if close_paragraph_as_html {
                close_paragraph_as_html = false;
                out.push((Event::Html("</p>\n".into()), range));
                continue;
            }
        }
        let event = match (event, next_block_attributes.take()) {
            (Event::Start(Tag::CodeBlock(kind)), Some(attributes)) => {
                let info = match &kind {
                    CodeBlockKind::Fenced(info) => info.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                let info = format!("{info} {}", attributes.to_markdown());
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info.into())))
            }
            (Event::Start(Tag::Paragraph), Some(attributes)) => {
                close_paragraph_as_html = true;
                Event::Html(format!("<p{}>", attributes.to_html()).into())
            }
            (
                Event::Start(Tag::Heading {
                    level,
                    id,
                    mut classes,
                    mut attrs,
                }),
                Some(attributes),
            ) => {
                classes.extend(attributes.classes.into_iter().map(CowStr::from));
                attrs.extend(
                    attributes
                        .properties
                        .into_iter()
                        .map(|(name, value)| (CowStr::from(name), value.map(CowStr::from))),
                );
                let id = attributes.id.map(CowStr::from).or(id);
                Event::Start(Tag::Heading {
                    level,
                    id,
                    classes,
                    attrs,
                })
            }
            (event, _) => event,
        };
        if matches!(event, Event::Html(_)) && close_paragraph_as_html {
            block_start = None;
        }
        out.push((event, range));
    }
    if !run.is_empty() {
        finish_run(&mut run, &mut out, block_start);
    }
    (out, headings)
}

/// The heading a reference link with no definition points to, as Markdig's auto identifiers
/// register every heading's text as a link reference.
pub(super) fn heading_links(headings: &[Heading]) -> HashMap<String, String> {
    let mut links = HashMap::new();
    for heading in headings {
        links.insert(heading.raw.clone(), format!("#{}", heading.id));
    }
    links
}

pub(super) fn heading_link_key(label: &str) -> String {
    normalize_label(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urilizes_like_markdig() {
        for (text, id) in [
            ("This is a heading", "this-is-a-heading"),
            ("This - is a &@! heading _ with . and ! -", "this-is-a-heading_with.and"),
            ("1.0 This is a heading", "this-is-a-heading"),
            ("1.0 & ^ % *", ""),
            ("Café crème", "cafe-creme"),
            ("&ldquo;Hello&rdquo;", "ldquohellordquo"),
            ("日本語 title", "title"),
        ] {
            assert_eq!(urilize(text), id, "{text}");
        }
    }

    #[test]
    fn matches_autolinks_like_markdig() {
        let link = |text: &str| match_autolink(text).map(|link| (link.url, link.text));
        assert_eq!(
            link("www.commonmark.org."),
            Some(("http://www.commonmark.org".into(), "www.commonmark.org".into()))
        );
        assert_eq!(
            link("www.google.com/search?q=Markup+(business))"),
            Some((
                "http://www.google.com/search?q=Markup+(business)".into(),
                "www.google.com/search?q=Markup+(business)".into()
            ))
        );
        assert_eq!(
            link("mailto:email@test.com is"),
            Some(("mailto:email@test.com".into(), "email@test.com".into()))
        );
        assert_eq!(
            link("tel:+1555123456"),
            Some(("tel:+1555123456".into(), "+1555123456".into()))
        );
        assert_eq!(
            link("www.google.com/search?q=commonmark&hl;"),
            Some((
                "http://www.google.com/search?q=commonmark".into(),
                "www.google.com/search?q=commonmark".into()
            ))
        );
        for text in [
            "http:/www.google.com",
            "mailto:@test.com",
            "www.x",
            "www._test.foo",
            "http://te_st.foo",
            "https://[your-domain]/api",
            "http://test",
        ] {
            assert!(match_autolink(text).is_none(), "{text}");
        }
    }

    #[test]
    fn matches_longest_emoji() {
        assert_eq!(match_emoji(":smile: x"), Some((7, "😄")));
        assert_eq!(match_emoji(":-) x"), Some((3, "😃")));
        assert_eq!(match_emoji("<-> x"), Some((3, "↔")));
        assert_eq!(match_emoji(":not_an_emoji:"), None);
    }
}
