//! A port of ColorCode 2.0.15 (<https://github.com/CommunityToolkit/ColorCode-Universal>), the
//! highlighter Markdown.ColorCode adds to the original's Markdig pipeline. Its HTML formatter writes
//! inline styles from the Visual Studio light or dark style dictionary. The language rules are .NET
//! regular expressions; they are kept as written and translated to fancy-regex when first used.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;
use std::sync::{LazyLock, OnceLock};

use fancy_regex::{Captures, Regex, RegexBuilder};

mod languages;

use languages::{DEFAULT_DARK, DEFAULT_LIGHT, LANGUAGES};

struct Language {
    id: &'static str,
    aliases: &'static [&'static str],
    rules: &'static [Rule],
}

struct Rule {
    pattern: &'static str,
    captures: &'static [(usize, &'static str)],
}

struct Style {
    scope: &'static str,
    foreground: Option<&'static str>,
    background: Option<&'static str>,
    italic: bool,
    bold: bool,
}

const PLAIN_TEXT: &str = "Plain Text";

/// Rules that use .NET balancing groups, which fancy-regex lacks, rewritten with a recursive group.
/// Empty groups keep the number of unnamed groups, so the groups of the later rules keep their scope.
const REWRITES: &[(&str, &str)] = &[
    (
        r#"/\*([^*/]|/(?!\*)|\*(?!/))*(((?<comment>/\*)([^*/]|/(?!\*)|\*(?!/))*)+((?<-comment>\*/)([^*/]|/(?!\*)|\*(?!/))*)+)*(\*+/)"#,
        r#"/\*(?:[^*/]|/(?!\*)|\*(?!/)|(?<comment>/\*(?:[^*/]|/(?!\*)|\*(?!/)|\g<comment>)*\*/))*(\*+/)()()()()()()"#,
    ),
    (
        "{-+([^-{}]|{(?!-)|-(?!})|(?<!-)})*(?>(?>(?<comment>{-)([^-{}]|{(?!-)|-(?!})|(?<!-)})*)+(?>(?<-comment>-})([^-{}]|{(?!-)|-(?!})|(?<!-)})*)+)*(-+})",
        "{-+(?:[^-{}]|{(?!-)|-(?!})|(?<!-)}|(?<comment>{-(?:[^-{}]|{(?!-)|-(?!})|(?<!-)}|\\g<comment>)*-}))*(-+})()()()",
    ),
];

const LANGUAGE_PREFIX: char = '&';

/// .NET backtracks without limit. Ten times fancy-regex's default lets rules such as C#'s strings
/// scan long lines; past it the block falls back to plain code.
const BACKTRACK_LIMIT: usize = 10_000_000;

/// Highlights `code` like ColorCode's HtmlFormatter, or None when ColorCode has no language for
/// `language_id` (matched by id or alias like Languages.FindById) — then the caller renders a plain
/// code block. None also stands for the cases where the original throws while highlighting.
pub(super) fn highlight(code: &str, language_id: &str, dark: bool) -> Option<String> {
    if language_id.trim().is_empty() {
        return None;
    }
    let language = compiled(find_language(language_id)?)?;
    let styles = if dark { DEFAULT_DARK } else { DEFAULT_LIGHT };
    let plain = style(styles, PLAIN_TEXT);

    let mut html = String::new();
    write_element_start(
        &mut html,
        "div",
        plain.and_then(|style| style.foreground),
        plain.and_then(|style| style.background),
        false,
        false,
    );
    write_element_start(&mut html, "pre", None, None, false, false);
    html.push('\n');
    if !code.is_empty() {
        parse(code, language, styles, &mut html)?;
    }
    html.push_str("\n</pre></div>");
    Some(html)
}

fn find_language(id: &str) -> Option<usize> {
    let id = id.to_lowercase();
    LANGUAGES
        .iter()
        .position(|language| language.id.to_lowercase() == id || language.aliases.contains(&id.as_str()))
}

static COMPILED: LazyLock<Vec<OnceLock<Option<CompiledLanguage>>>> =
    LazyLock::new(|| LANGUAGES.iter().map(|_| OnceLock::new()).collect());

fn compiled(index: usize) -> Option<&'static CompiledLanguage> {
    COMPILED[index]
        .get_or_init(|| CompiledLanguage::new(&LANGUAGES[index]))
        .as_ref()
}

struct CompiledLanguage {
    pattern: Pattern,
    /// The scope of each .NET group number of `pattern`.
    captures: Vec<Option<&'static str>>,
}

impl CompiledLanguage {
    /// Joins the rules into one alternation like ColorCode's LanguageCompiler, including the way it
    /// counts each rule's groups.
    fn new(language: &Language) -> Option<Self> {
        let mut source = String::from("(?x)\n");
        let mut captures = vec![None];
        for (position, rule) in language.rules.iter().enumerate() {
            if position > 0 {
                source.push_str("\n\n|\n\n");
            }
            source.push_str("(?-xis)(?m)(");
            source.push_str(rewritten(rule.pattern));
            source.push_str(")(?x)");
            for group in 0..=count_captures(rule.pattern) {
                captures.push(
                    rule.captures
                        .iter()
                        .find(|(index, _)| *index == group)
                        .map(|&(_, scope)| scope),
                );
            }
        }
        Some(Self {
            pattern: Pattern::new(&source)?,
            captures,
        })
    }
}

fn rewritten(pattern: &'static str) -> &'static str {
    REWRITES
        .iter()
        .find(|(original, _)| *original == pattern)
        .map_or(pattern, |(_, rewrite)| rewrite)
}

/// Counts the opening parentheses that are not escaped, not followed by `?` and not preceded by
/// `(?`, as ColorCode's `(?<!(\\|(?!\\)\(\?))\((?!\?)` does.
fn count_captures(pattern: &str) -> usize {
    let chars: Vec<char> = pattern.chars().collect();
    (0..chars.len())
        .filter(|&i| {
            chars[i] == '('
                && chars.get(i + 1) != Some(&'?')
                && !(i >= 1 && chars[i - 1] == '\\')
                && !(i >= 2 && chars[i - 2] == '(' && chars[i - 1] == '?')
        })
        .count()
}

fn parse(code: &str, language: &CompiledLanguage, styles: &[Style], html: &mut String) -> Option<()> {
    let mut current = 0;
    for captures in language.pattern.regex.captures_iter(code) {
        let captures = captures.ok()?;
        let matched = captures.get(0)?;
        if matched.start() > current {
            write(html, styles, &code[current..matched.start()], &Arena::default(), &[])?;
        }
        if !matched.as_str().is_empty() {
            let mut arena = Arena::default();
            let scopes = captured_styles(&captures, matched.start(), language, code, &mut arena)?;
            let tree = arena.tree(scopes)?;
            write(html, styles, matched.as_str(), &arena, &tree)?;
        }
        current = matched.end();
    }
    if current < code.len() {
        write(html, styles, &code[current..], &Arena::default(), &[])?;
    }
    Some(())
}

fn captured_styles(
    captures: &Captures<str>,
    match_start: usize,
    language: &CompiledLanguage,
    text: &str,
    arena: &mut Arena,
) -> Option<Vec<usize>> {
    let mut history = HashMap::new();
    language.pattern.collect(captures, text, &mut history).ok()?;
    let mut scopes = Vec::new();
    for (group, scope) in language.captures.iter().enumerate() {
        let (Some(scope), Some(ranges)) = (scope, history.get(&group)) else {
            continue;
        };
        if ranges.last().is_none_or(|range| range.is_empty()) {
            continue;
        }
        for range in ranges {
            let index = range.start.checked_sub(match_start)?;
            match scope.strip_prefix(LANGUAGE_PREFIX) {
                Some(nested) => nested_styles(&text[range.clone()], index, nested, arena, &mut scopes)?,
                None => scopes.push(arena.add(scope, index, range.len())),
            }
        }
    }
    Some(scopes)
}

/// Highlights a capture with another language. Like the original, every scope of a match's tree is
/// shifted by `offset` once per root of that tree.
fn nested_styles(
    value: &str,
    offset: usize,
    language_id: &str,
    arena: &mut Arena,
    scopes: &mut Vec<usize>,
) -> Option<()> {
    let language = compiled(find_language(language_id)?)?;
    for captures in language.pattern.regex.captures_iter(value) {
        let captures = captures.ok()?;
        let fragment = captured_styles(&captures, 0, language, value, arena)?;
        let tree = arena.tree(fragment)?;
        for &root in &tree {
            for &scope in &tree {
                arena.shift(scope, offset);
            }
            scopes.push(root);
        }
    }
    Some(())
}

struct Scope {
    name: &'static str,
    index: usize,
    length: usize,
    parent: Option<usize>,
    children: Vec<usize>,
}

#[derive(Default)]
struct Arena {
    scopes: Vec<Scope>,
}

impl Arena {
    fn add(&mut self, name: &'static str, index: usize, length: usize) -> usize {
        self.scopes.push(Scope {
            name,
            index,
            length,
            parent: None,
            children: Vec::new(),
        });
        self.scopes.len() - 1
    }

    fn end(&self, scope: usize) -> usize {
        self.scopes[scope].index + self.scopes[scope].length
    }

    fn shift(&mut self, scope: usize, amount: usize) {
        self.scopes[scope].index += amount;
        for child in self.scopes[scope].children.clone() {
            self.shift(child, amount);
        }
    }

    fn add_child(&mut self, parent: usize, child: usize) -> Option<()> {
        if self.scopes[child].parent.is_some() {
            return None;
        }
        self.scopes[child].parent = Some(parent);
        self.scopes[parent].children.push(child);
        Some(())
    }

    /// Nests the scopes like LanguageParser.CreateCapturedStyleTree. A scope that climbs past the
    /// roots becomes a root and leaves no current scope, so the next scope becomes a root too.
    fn tree(&mut self, mut scopes: Vec<usize>) -> Option<Vec<usize>> {
        scopes.sort_by_key(|&scope| self.scopes[scope].index);
        let mut tree = Vec::new();
        let mut current = None;
        for scope in scopes {
            let Some(mut parent) = current else {
                tree.push(scope);
                current = Some(scope);
                continue;
            };
            loop {
                if self.scopes[scope].index >= self.scopes[parent].index && self.end(scope) <= self.end(parent) {
                    self.add_child(parent, scope)?;
                    current = Some(scope);
                    break;
                }
                match self.scopes[parent].parent {
                    Some(grandparent) => parent = grandparent,
                    None => {
                        tree.push(scope);
                        current = None;
                        break;
                    }
                }
            }
        }
        Some(tree)
    }

    fn insertions(&self, scope: usize, insertions: &mut Vec<(usize, Option<usize>)>) {
        insertions.push((self.scopes[scope].index, Some(scope)));
        for &child in &self.scopes[scope].children {
            self.insertions(child, insertions);
        }
        insertions.push((self.end(scope), None));
    }
}

fn write(html: &mut String, styles: &[Style], source: &str, arena: &Arena, roots: &[usize]) -> Option<()> {
    let mut insertions = Vec::new();
    for &root in roots {
        arena.insertions(root, &mut insertions);
    }
    insertions.sort_by_key(|&(index, _)| index);
    let mut offset = 0;
    for (index, scope) in insertions {
        html_encode(html, source.get(offset..index)?);
        match scope {
            Some(scope) => {
                let style = style(styles, arena.scopes[scope].name);
                write_element_start(
                    html,
                    "span",
                    style.and_then(|style| style.foreground),
                    style.and_then(|style| style.background),
                    style.is_some_and(|style| style.italic),
                    style.is_some_and(|style| style.bold),
                );
            }
            None => html.push_str("</span>"),
        }
        offset = index;
    }
    html_encode(html, source.get(offset..)?);
    Some(())
}

fn style<'a>(styles: &'a [Style], scope: &str) -> Option<&'a Style> {
    styles.iter().find(|style| style.scope == scope)
}

fn write_element_start(
    html: &mut String,
    element: &str,
    foreground: Option<&str>,
    background: Option<&str>,
    italic: bool,
    bold: bool,
) {
    let foreground = foreground.filter(|color| !color.trim().is_empty());
    let background = background.filter(|color| !color.trim().is_empty());
    html.push('<');
    html.push_str(element);
    if foreground.is_some() || background.is_some() || italic || bold {
        html.push_str(" style=\"");
        if let Some(color) = foreground {
            let _ = write!(html, "color:{};", to_html_color(color));
        }
        if let Some(color) = background {
            let _ = write!(html, "background-color:{};", to_html_color(color));
        }
        if italic {
            html.push_str("font-style: italic;");
        }
        if bold {
            html.push_str("font-weight: bold;");
        }
        html.push('"');
    }
    html.push('>');
}

/// Keeps the last six characters of an ARGB color, which also repairs the dictionary's `#FF#E6E6E6`.
fn to_html_color(color: &str) -> String {
    format!("#{}", &color[color.len().saturating_sub(6)..])
}

/// Encodes like .NET's WebUtility.HtmlEncode.
fn html_encode(html: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '"' => html.push_str("&quot;"),
            '\'' => html.push_str("&#39;"),
            '&' => html.push_str("&amp;"),
            '\u{a0}'..='\u{ff}' | '\u{10000}'.. => {
                let _ = write!(html, "&#{};", c as u32);
            }
            c => html.push(c),
        }
    }
}

/// A .NET regular expression translated to fancy-regex. fancy-regex keeps only the last capture of
/// a repeated group while .NET keeps them all, so each repetition that holds groups is wrapped in a
/// group of its own and its body is matched again, one iteration at a time.
struct Pattern {
    regex: Regex,
    /// The fancy-regex group of each .NET group number.
    groups: Vec<(usize, usize)>,
    repeats: Vec<Repeat>,
}

struct Repeat {
    wrapper: usize,
    body: Pattern,
    /// The .NET group numbers inside the repetition.
    groups: Vec<usize>,
}

impl Pattern {
    fn new(source: &str) -> Option<Self> {
        let mut emitter = Emitter::default();
        emitter.sequence(&Parser::new(source).parse()?);
        emitter.build()
    }

    /// The pattern for one iteration of a repetition. An empty alternative is left out: it ends the
    /// repetition in .NET, so the iterations that consumed text took one of the others.
    fn from_body(node: &Node, prefix: &str) -> Option<Self> {
        let mut emitter = Emitter {
            out: prefix.to_string(),
            ..Emitter::default()
        };
        match node {
            Node::Group(kind, alternatives) if alternatives.iter().any(|alternative| !alternative.is_empty()) => {
                emitter.group(kind, alternatives.iter().filter(|alternative| !alternative.is_empty()))
            }
            node => emitter.node(node),
        }
        emitter.build()
    }

    /// Gathers every capture of each .NET group, in the order .NET records them.
    fn collect(
        &self,
        captures: &Captures<str>,
        text: &str,
        history: &mut HashMap<usize, Vec<Range<usize>>>,
    ) -> fancy_regex::Result<()> {
        for &(net, group) in &self.groups {
            if self.repeats.iter().any(|repeat| repeat.groups.contains(&net)) {
                continue;
            }
            if let Some(capture) = captures.get(group) {
                history.entry(net).or_default().push(capture.range());
            }
        }
        for repeat in &self.repeats {
            let Some(span) = captures.get(repeat.wrapper) else {
                continue;
            };
            let mut position = span.start();
            while position < span.end() {
                let Some(iteration) = repeat.body.iteration(text, position, span.end())? else {
                    break;
                };
                let end = iteration.get(0).map_or(position, |matched| matched.end());
                repeat.body.collect(&iteration, text, history)?;
                if end == position {
                    break;
                }
                position = end;
            }
        }
        Ok(())
    }

    fn iteration<'t>(
        &self,
        text: &'t str,
        position: usize,
        limit: usize,
    ) -> fancy_regex::Result<Option<Captures<'t, str>>> {
        if let Some(captures) = self.regex.captures_from_pos(text, position)?
            && captures.get(0).is_some_and(|matched| matched.end() <= limit)
        {
            return Ok(Some(captures));
        }
        self.regex.captures_from_pos(&text[..limit], position)
    }
}

#[derive(Clone, Copy, Default)]
struct Flags {
    ignore_case: bool,
    multiline: bool,
    single_line: bool,
    whitespace: bool,
}

impl Flags {
    fn apply(mut self, spec: &str) -> Option<Self> {
        let mut on = true;
        for c in spec.chars() {
            match c {
                '-' => on = false,
                'i' => self.ignore_case = on,
                'm' => self.multiline = on,
                's' => self.single_line = on,
                'x' => self.whitespace = on,
                _ => return None,
            }
        }
        Some(self)
    }

    /// The flags fancy-regex needs. Whitespace mode is resolved while parsing, because .NET keeps
    /// whitespace inside character classes and fancy-regex does not.
    fn group(self, suffix: &str) -> String {
        let (mut on, mut off) = (String::new(), String::new());
        for (set, flag) in [(self.ignore_case, 'i'), (self.multiline, 'm'), (self.single_line, 's')] {
            if set { on.push(flag) } else { off.push(flag) }
        }
        if !off.is_empty() {
            off.insert(0, '-');
        }
        format!("(?{on}{off}{suffix}")
    }
}

enum GroupKind {
    Capture(usize),
    Named(String),
    Other(String),
}

enum Node {
    Text(String),
    Flags(Flags),
    Group(GroupKind, Vec<Vec<Node>>),
    Quantified {
        node: Box<Node>,
        quantifier: String,
        many: bool,
        flags: Flags,
    },
}

impl Node {
    fn has_capture(&self) -> bool {
        match self {
            Node::Group(GroupKind::Capture(_), _) => true,
            Node::Group(_, alternatives) => alternatives.iter().flatten().any(Node::has_capture),
            Node::Quantified { node, .. } => node.has_capture(),
            Node::Text(_) | Node::Flags(_) => false,
        }
    }
}

struct Parser {
    chars: Vec<char>,
    position: usize,
    flags: Flags,
    groups: usize,
}

impl Parser {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            position: 0,
            flags: Flags::default(),
            groups: 0,
        }
    }

    fn parse(mut self) -> Option<Vec<Node>> {
        let alternatives = self.alternatives()?;
        (self.position == self.chars.len()).then(|| vec![Node::Group(GroupKind::Other("(?:".into()), alternatives)])
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.position + offset).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.position += 1;
        Some(c)
    }

    fn skip_ignored(&mut self) {
        while self.flags.whitespace {
            match self.peek() {
                Some(' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}') => self.position += 1,
                Some('#') => while self.next().is_some_and(|c| c != '\n') {},
                _ => break,
            }
        }
    }

    fn alternatives(&mut self) -> Option<Vec<Vec<Node>>> {
        let mut alternatives = vec![Vec::new()];
        loop {
            self.skip_ignored();
            match self.peek() {
                None | Some(')') => return Some(alternatives),
                Some('|') => {
                    self.position += 1;
                    alternatives.push(Vec::new());
                }
                Some(_) => {
                    let flags = self.flags;
                    if let Some(node) = self.atom()? {
                        let node = self.quantifier(node, flags);
                        alternatives.last_mut()?.push(node);
                    }
                }
            }
        }
    }

    fn quantifier(&mut self, node: Node, flags: Flags) -> Node {
        self.skip_ignored();
        let start = self.position;
        let many = match self.peek() {
            Some('*' | '+') => {
                self.position += 1;
                true
            }
            Some('?') => {
                self.position += 1;
                false
            }
            Some('{') => match self.counted() {
                Some(many) => many,
                None => return node,
            },
            _ => return node,
        };
        if self.peek() == Some('?') {
            self.position += 1;
        }
        Node::Quantified {
            node: Box::new(node),
            quantifier: self.chars[start..self.position].iter().collect(),
            many,
            flags,
        }
    }

    /// Reads `{n}`, `{n,}` or `{n,m}`, telling whether it repeats more than once.
    fn counted(&mut self) -> Option<bool> {
        let rest: String = self.chars[self.position..].iter().take_while(|&&c| c != '}').collect();
        let (min, max) = rest
            .strip_prefix('{')?
            .split_once(',')
            .unwrap_or((&rest[1..], &rest[1..]));
        if min.is_empty() || !min.chars().all(|c| c.is_ascii_digit()) || !max.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        if self.chars.get(self.position + rest.chars().count()) != Some(&'}') {
            return None;
        }
        self.position += rest.chars().count() + 1;
        Some(max.is_empty() || max.parse::<u64>().ok()? > 1)
    }

    fn atom(&mut self) -> Option<Option<Node>> {
        let text = match self.next()? {
            '(' => return self.group(),
            '[' => self.class()?,
            '\\' => self.escape()?,
            c @ ('.' | '^' | '$') => c.to_string(),
            c => literal(c),
        };
        Some(Some(Node::Text(text)))
    }

    fn group(&mut self) -> Option<Option<Node>> {
        if self.peek() != Some('?') {
            self.groups += 1;
            let index = self.groups;
            return self.group_body(GroupKind::Capture(index), self.flags);
        }
        self.position += 1;
        match self.peek()? {
            '#' => {
                while self.next()? != ')' {}
                Some(None)
            }
            ':' => {
                self.position += 1;
                self.group_body(GroupKind::Other("(?:".into()), self.flags)
            }
            c @ ('=' | '!' | '>') => {
                self.position += 1;
                self.group_body(GroupKind::Other(format!("(?{c}")), self.flags)
            }
            '<' if matches!(self.peek_at(1), Some('=' | '!')) => {
                let open = format!("(?<{}", self.peek_at(1)?);
                self.position += 2;
                self.group_body(GroupKind::Other(open), self.flags)
            }
            open @ ('<' | '\'') => {
                self.position += 1;
                let close = if open == '<' { '>' } else { '\'' };
                let mut name = String::new();
                loop {
                    match self.next()? {
                        c if c == close => break,
                        c => name.push(c),
                    }
                }
                let kind = if name.contains('-') {
                    GroupKind::Other("(?:".into())
                } else {
                    GroupKind::Named(name)
                };
                self.group_body(kind, self.flags)
            }
            '(' => {
                self.position += 1;
                let mut name = String::new();
                loop {
                    match self.next()? {
                        ')' => break,
                        c if c.is_alphanumeric() || c == '_' => name.push(c),
                        _ => return None,
                    }
                }
                let open = if name.chars().all(|c| c.is_ascii_digit()) {
                    format!("(?({name})")
                } else {
                    format!("(?(<{name}>)")
                };
                self.group_body(GroupKind::Other(open), self.flags)
            }
            _ => {
                let mut spec = String::new();
                loop {
                    match self.next()? {
                        ')' => {
                            self.flags = self.flags.apply(&spec)?;
                            return Some(Some(Node::Flags(self.flags)));
                        }
                        ':' => {
                            let flags = self.flags.apply(&spec)?;
                            return self.group_body(GroupKind::Other(flags.group(":")), flags);
                        }
                        c => spec.push(c),
                    }
                }
            }
        }
    }

    fn group_body(&mut self, kind: GroupKind, flags: Flags) -> Option<Option<Node>> {
        let outer = self.flags;
        self.flags = flags;
        let alternatives = self.alternatives()?;
        (self.next()? == ')').then_some(())?;
        self.flags = outer;
        Some(Some(Node::Group(kind, alternatives)))
    }

    fn escape(&mut self) -> Option<String> {
        let c = self.next()?;
        Some(match c {
            'b' | 'B' | 'A' | 'z' | 'Z' | 'G' | 'd' | 'D' | 'w' | 'W' | 's' | 'S' => format!("\\{c}"),
            'g' if self.peek() == Some('<') => {
                let name: String = self.chars[self.position..].iter().take_while(|&&c| c != '>').collect();
                self.position += name.chars().count() + 1;
                format!("\\g{name}>")
            }
            '1'..='9' | 'k' | 'p' | 'P' => return None,
            c => literal(self.escaped_char(c)?),
        })
    }

    /// The character an escape such as `\t` or `\x41` stands for.
    fn escaped_char(&mut self, c: char) -> Option<char> {
        Some(match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'f' => '\u{c}',
            'v' => '\u{b}',
            'e' => '\u{1b}',
            'a' => '\u{7}',
            'x' => self.hex(2)?,
            'u' => self.hex(4)?,
            'c' => char::from_u32(u32::from(self.next()?) & 31)?,
            '0' => {
                let digits: String = self.chars[self.position..]
                    .iter()
                    .take(2)
                    .take_while(|&&c| ('0'..='7').contains(&c))
                    .collect();
                self.position += digits.len();
                char::from_u32(u32::from_str_radix(&format!("0{digits}"), 8).ok()?)?
            }
            c => c,
        })
    }

    fn hex(&mut self, length: usize) -> Option<char> {
        let digits: String = self.chars.get(self.position..self.position + length)?.iter().collect();
        self.position += length;
        char::from_u32(u32::from_str_radix(&digits, 16).ok()?)
    }

    fn class(&mut self) -> Option<String> {
        let mut out = String::from("[");
        if self.peek() == Some('^') {
            self.position += 1;
            out.push('^');
        }
        let mut first = true;
        loop {
            let c = self.next()?;
            if c == ']' && !first {
                break;
            }
            first = false;
            let item = self.class_item(c)?;
            if let ClassItem::Char(low) = item
                && self.peek() == Some('-')
                && self.peek_at(1).is_some_and(|c| c != ']')
            {
                self.position += 1;
                let next = self.next()?;
                let ClassItem::Char(high) = (next != '[').then(|| self.class_item(next))?? else {
                    return None;
                };
                out.push_str(&literal(low));
                out.push('-');
                out.push_str(&literal(high));
                continue;
            }
            match item {
                ClassItem::Char(c) => out.push_str(&literal(c)),
                ClassItem::Set(set) => out.push_str(&set),
            }
        }
        out.push(']');
        Some(out)
    }

    fn class_item(&mut self, c: char) -> Option<ClassItem> {
        if c != '\\' {
            return Some(ClassItem::Char(c));
        }
        Some(match self.next()? {
            c @ ('d' | 'D' | 'w' | 'W' | 's' | 'S') => ClassItem::Set(format!("\\{c}")),
            'p' | 'P' => return None,
            'b' => ClassItem::Char('\u{8}'),
            c => ClassItem::Char(self.escaped_char(c)?),
        })
    }
}

enum ClassItem {
    Char(char),
    Set(String),
}

/// Writes a character so that fancy-regex reads it literally, in or out of a class.
fn literal(c: char) -> String {
    match c {
        '<' | '>' => c.to_string(),
        c if c.is_ascii_punctuation() => format!("\\{c}"),
        c if c.is_ascii_graphic() || !c.is_ascii() => c.to_string(),
        c => format!("\\x{{{:x}}}", u32::from(c)),
    }
}

#[derive(Default)]
struct Emitter {
    out: String,
    next_group: usize,
    groups: Vec<(usize, usize)>,
    repeats: Vec<Repeat>,
}

impl Emitter {
    fn build(self) -> Option<Pattern> {
        Some(Pattern {
            regex: RegexBuilder::new(&self.out)
                .backtrack_limit(BACKTRACK_LIMIT)
                .build()
                .ok()?,
            groups: self.groups,
            repeats: self.repeats,
        })
    }

    fn sequence(&mut self, nodes: &[Node]) {
        for node in nodes {
            self.node(node);
        }
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Text(text) => self.out.push_str(text),
            Node::Flags(flags) => self.out.push_str(&flags.group(")")),
            Node::Group(kind, alternatives) => self.group(kind, alternatives.iter()),
            Node::Quantified {
                node,
                quantifier,
                many,
                flags,
            } => {
                if !*many || !node.has_capture() {
                    self.node(node);
                    self.out.push_str(quantifier);
                    return;
                }
                self.next_group += 1;
                let wrapper = self.next_group;
                let (groups_before, repeats_before) = (self.groups.len(), self.repeats.len());
                self.out.push('(');
                self.node(node);
                self.out.push_str(quantifier);
                self.out.push(')');
                if let Some(body) = Pattern::from_body(node, &flags.group(")\\G")) {
                    self.repeats.truncate(repeats_before);
                    self.repeats.push(Repeat {
                        wrapper,
                        body,
                        groups: self.groups[groups_before..].iter().map(|&(net, _)| net).collect(),
                    });
                }
            }
        }
    }

    fn group<'a>(&mut self, kind: &GroupKind, alternatives: impl Iterator<Item = &'a Vec<Node>>) {
        match kind {
            GroupKind::Capture(net) => {
                self.next_group += 1;
                self.groups.push((*net, self.next_group));
                self.out.push('(');
            }
            GroupKind::Named(name) => {
                self.next_group += 1;
                let _ = write!(self.out, "(?<{name}>");
            }
            GroupKind::Other(open) => self.out.push_str(open),
        }
        for (position, alternative) in alternatives.enumerate() {
            if position > 0 {
                self.out.push('|');
            }
            self.sequence(alternative);
        }
        self.out.push(')');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT_HEADER: &str = "<div style=\"color:#000000;background-color:#FFFFFF;\"><pre>\n";
    const FOOTER: &str = "\n</pre></div>";

    fn light(code: &str, language: &str) -> String {
        let html = highlight(code, language, false).unwrap();
        html.strip_prefix(LIGHT_HEADER)
            .unwrap()
            .strip_suffix(FOOTER)
            .unwrap()
            .to_string()
    }

    fn span(color: &str, text: &str) -> String {
        format!("<span style=\"color:{color};\">{text}</span>")
    }

    #[test]
    fn compiles_every_language() {
        for (index, language) in LANGUAGES.iter().enumerate() {
            assert!(compiled(index).is_some(), "{}", language.id);
        }
    }

    #[test]
    fn rewrites_keep_the_unnamed_groups() {
        let groups = |pattern: &str| {
            let mut parser = Parser::new(pattern);
            parser.alternatives().unwrap();
            parser.groups
        };
        for (original, rewrite) in REWRITES {
            assert!(
                LANGUAGES
                    .iter()
                    .flat_map(|language| language.rules)
                    .any(|rule| rule.pattern == *original)
            );
            assert_eq!(groups(original), groups(rewrite));
            assert_eq!(count_captures(original), groups(original));
        }
    }

    #[test]
    fn finds_languages_by_id_or_alias_ignoring_case() {
        for (id, expected) in [
            ("C#", "c#"),
            ("csharp", "c#"),
            ("CS", "c#"),
            ("js", "javascript"),
            ("Html", "html"),
            ("htm", "html"),
            ("XAML", "xml"),
            ("aspx-cs", "aspx(c#)"),
            ("visual basic", "vb.net"),
            ("ts", "typescript"),
            ("pwsh", "powershell"),
            ("py", "python"),
        ] {
            assert_eq!(
                find_language(id).map(|index| LANGUAGES[index].id),
                Some(expected),
                "{id}"
            );
        }
        assert_eq!(highlight("fn main() {}", "rust", false), None);
        assert_eq!(highlight("x", " ", false), None);
    }

    #[test]
    fn writes_only_the_frame_for_empty_code() {
        assert_eq!(highlight("", "json", false).unwrap(), format!("{LIGHT_HEADER}{FOOTER}"));
    }

    #[test]
    fn highlights_csharp() {
        assert_eq!(
            light("// c\nvar s = \"é'😀<\";", "cs"),
            format!(
                "{}\n{} s = {};",
                span("#008000", "// c"),
                span("#0000FF", "var"),
                span("#A31515", "&quot;&#233;&#39;&#128512;&lt;&quot;")
            )
        );
    }

    #[test]
    fn uses_the_dark_style_dictionary() {
        assert_eq!(
            highlight("return \"x\";", "c#", true).unwrap(),
            "<div style=\"color:#DADADA;background-color:#1E1E1E;\"><pre>\n\
             <span style=\"color:#569CD6;\">return</span> <span style=\"color:#D69D85;\">&quot;x&quot;</span>;\n</pre></div>"
        );
    }

    #[test]
    fn highlights_json() {
        assert_eq!(
            light("{\"a\": [1, true, \"x\"]}", "json"),
            format!(
                "{{{}: [{}, {}, {}]}}",
                span("#FF8700", "&quot;a&quot;"),
                span("#00d700", "1"),
                span("#af87ff", "true"),
                span("#008B8B", "&quot;x&quot;")
            )
        );
    }

    #[test]
    fn highlights_every_attribute_and_nested_javascript_in_html() {
        let delimiter = |text| span("#0000FF", text);
        let element = |text| span("#A31515", text);
        let attribute = |text| span("#FF0000", text);
        let value = |text| span("#0000FF", text);
        assert_eq!(
            light(
                "<p class=\"a\" title=\"b\">x &amp; y</p>\n<script>if (a) { return; }</script>",
                "html"
            ),
            [
                delimiter("&lt;"),
                element("p"),
                " ".into(),
                attribute("class"),
                value("="),
                value("&quot;a&quot;"),
                " ".into(),
                attribute("title"),
                value("="),
                value("&quot;b&quot;"),
                delimiter("&gt;"),
                "x ".into(),
                span("#FF0000", "&amp;amp;"),
                " y".into(),
                delimiter("&lt;/"),
                element("p"),
                delimiter("&gt;"),
                "\n".into(),
                delimiter("&lt;"),
                element("script"),
                delimiter("&gt;"),
                span("#0000FF", "if"),
                " (a) { ".into(),
                span("#0000FF", "return"),
                "; }".into(),
                delimiter("&lt;/"),
                element("script"),
                delimiter("&gt;"),
            ]
            .concat()
        );
    }

    #[test]
    fn highlights_xml_attributes_after_the_empty_alternative() {
        assert_eq!(
            light("<a x=\"1\" y=\"2\"/>", "xml"),
            [
                span("#0000FF", "&lt;"),
                span("#A31515", "a"),
                " ".into(),
                span("#FF0000", "x"),
                span("#0000FF", "="),
                span("#000000", "&quot;"),
                span("#0000FF", "1"),
                span("#000000", "&quot;"),
                " ".into(),
                span("#FF0000", "y"),
                span("#0000FF", "="),
                span("#000000", "&quot;"),
                span("#0000FF", "2"),
                span("#000000", "&quot;"),
                span("#0000FF", "/&gt;"),
            ]
            .concat()
        );
    }

    #[test]
    fn highlights_sql() {
        assert_eq!(
            light("SELECT COUNT(*) FROM [t] WHERE id = 'x' -- note", "sql"),
            format!(
                "{} {}(*) {} [t] {} id = {} {}",
                span("#0000FF", "SELECT"),
                span("#FF00FF", "COUNT"),
                span("#0000FF", "FROM"),
                span("#0000FF", "WHERE"),
                span("#A31515", "&#39;x&#39;"),
                span("#008000", "-- note")
            )
        );
    }

    #[test]
    fn writes_unstyled_scopes_as_bare_spans() {
        assert_eq!(light("x = 1", "python"), "x = <span>1</span>");
    }

    #[test]
    fn highlights_nested_comments_without_balancing_groups() {
        assert_eq!(
            light("{- a {- b -} c -}", "haskell"),
            span("#008000", "{- a {- b -} c -}")
        );
        assert_eq!(light("/* a /* b */ c */", "koka"), span("#008000", "/* a /* b */ c */"));
    }
}
