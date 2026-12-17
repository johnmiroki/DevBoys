use std::sync::LazyLock;

use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenType {
    Word,
    String,
    Reserved,
    ReservedTopLevel,
    ReservedTopLevelNoIndent,
    ReservedNewLine,
    Operator,
    OpenParen,
    CloseParen,
    LineComment,
    BlockComment,
    Number,
    Placeholder,
}

/// A token of the query: `start` and `len` are byte offsets into the query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub start: usize,
    pub len: usize,
    pub kind: TokenType,
    pub preceding_whitespace_len: usize,
}

impl Token {
    pub fn text<'q>(&self, query: &'q str) -> &'q str {
        &query[self.start..self.start + self.len]
    }

    pub fn with_kind(self, kind: TokenType) -> Token {
        Token { kind, ..self }
    }

    fn is(&self, query: &str, kind: TokenType, word: &str) -> bool {
        self.kind == kind && self.text(query).eq_ignore_ascii_case(word)
    }

    pub fn is_and(&self, query: &str) -> bool {
        self.is(query, TokenType::ReservedNewLine, "AND")
    }

    pub fn is_between(&self, query: &str) -> bool {
        self.is(query, TokenType::Reserved, "BETWEEN")
    }

    pub fn is_limit(&self, query: &str) -> bool {
        self.is(query, TokenType::ReservedTopLevel, "LIMIT")
    }

    pub fn is_set(&self, query: &str) -> bool {
        self.is(query, TokenType::ReservedTopLevel, "SET")
    }

    pub fn is_by(&self, query: &str) -> bool {
        self.is(query, TokenType::Reserved, "BY")
    }

    pub fn is_window(&self, query: &str) -> bool {
        self.is(query, TokenType::ReservedTopLevel, "WINDOW")
    }

    pub fn is_end(&self, query: &str) -> bool {
        self.is(query, TokenType::CloseParen, "END")
    }

    pub fn is_values(&self, query: &str) -> bool {
        self.is(query, TokenType::ReservedTopLevel, "VALUES")
    }

    pub fn is_char(&self, query: &str, c: char) -> bool {
        self.len == c.len_utf8() && query[self.start..].starts_with(c)
    }
}

/// The lexical rules of a dialect, as given to the original `Tokenizer` constructor.
pub(super) struct TokenizerConfig {
    pub reserved: &'static [&'static str],
    pub reserved_top_level: &'static [&'static str],
    pub reserved_newline: &'static [&'static str],
    pub reserved_top_level_no_indent: &'static [&'static str],
    pub string_types: &'static [&'static str],
    pub open_parens: &'static [&'static str],
    pub close_parens: &'static [&'static str],
    pub indexed_placeholder_types: &'static [char],
    pub named_placeholder_types: &'static [char],
    pub line_comment_types: &'static [&'static str],
    pub special_word_chars: &'static [&'static str],
    pub operators: &'static [&'static str],
}

pub(super) struct Tokenizer {
    operator: Regex,
    line_comment: Regex,
    reserved_top_level: Regex,
    reserved_top_level_no_indent: Regex,
    reserved_newline: Regex,
    reserved_plain: Regex,
    word: Regex,
    string: fancy_regex::Regex,
    open_paren: Regex,
    close_paren: Regex,
    indexed_placeholder: Option<Regex>,
    named_placeholder: Option<Regex>,
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^((-\s*)?[0-9]+(\.[0-9]+)?([eE]-?[0-9]+(\.[0-9]+)?)?|0x[0-9a-fA-F]+|0b[01]+)\b").unwrap()
});

static BLOCK_COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^(/\*(.*?)*?(?:\*/|$))").unwrap());

const BASE_OPERATORS: &[&str] = &["<>", "<=", ">=", "&&", "||", "!="];

impl Tokenizer {
    pub fn new(config: &TokenizerConfig) -> Self {
        let operators: Vec<&str> = BASE_OPERATORS.iter().chain(config.operators).copied().collect();
        let named_placeholder_pattern = "[a-zA-Z0-9._$]+";
        Tokenizer {
            operator: operator_regex(&operators),
            line_comment: line_comment_regex(config.line_comment_types),
            reserved_top_level: reserved_word_regex(config.reserved_top_level),
            reserved_top_level_no_indent: reserved_word_regex(config.reserved_top_level_no_indent),
            reserved_newline: reserved_word_regex(config.reserved_newline),
            reserved_plain: reserved_word_regex(config.reserved),
            word: word_regex(config.special_word_chars),
            string: string_regex(config.string_types),
            open_paren: paren_regex(config.open_parens),
            close_paren: paren_regex(config.close_parens),
            indexed_placeholder: placeholder_regex(config.indexed_placeholder_types, "[0-9]*"),
            named_placeholder: placeholder_regex(config.named_placeholder_types, named_placeholder_pattern),
        }
    }

    pub fn tokenize(&self, input: &str) -> Vec<Token> {
        let mut tokens: Vec<Token> = Vec::new();
        let mut position = 0;
        while position < input.len() {
            let rest = &input[position..];
            let whitespace_len = rest.len() - rest.trim_start_matches(char::is_whitespace).len();
            position += whitespace_len;
            if position == input.len() {
                break;
            }
            let (kind, len) = self.next_token(input, position, tokens.last());
            tokens.push(Token {
                start: position,
                len,
                kind,
                preceding_whitespace_len: whitespace_len,
            });
            position += len;
        }
        tokens
    }

    fn next_token(&self, input: &str, position: usize, previous: Option<&Token>) -> (TokenType, usize) {
        let rest = &input[position..];
        let matched = |regex: &Regex| regex.find(rest).map(|m| m.len()).filter(|&len| len > 0);
        let as_kind = |kind: TokenType| move |len: usize| (kind, len);
        let after_dot = previous.is_some_and(|token| token.is_char(input, '.'));

        matched(&self.line_comment)
            .map(as_kind(TokenType::LineComment))
            .or_else(|| matched(&BLOCK_COMMENT).map(as_kind(TokenType::BlockComment)))
            .or_else(|| {
                self.string
                    .find(rest)
                    .ok()
                    .flatten()
                    .map(|m| m.end())
                    .filter(|&len| len > 0)
                    .map(as_kind(TokenType::String))
            })
            .or_else(|| matched(&self.open_paren).map(as_kind(TokenType::OpenParen)))
            .or_else(|| matched(&self.close_paren).map(as_kind(TokenType::CloseParen)))
            .or_else(|| {
                self.named_placeholder
                    .as_ref()
                    .and_then(matched)
                    .map(as_kind(TokenType::Placeholder))
            })
            .or_else(|| {
                self.indexed_placeholder
                    .as_ref()
                    .and_then(matched)
                    .map(as_kind(TokenType::Placeholder))
            })
            .or_else(|| matched(&NUMBER).map(as_kind(TokenType::Number)))
            .or_else(|| {
                if after_dot {
                    return None;
                }
                matched(&self.reserved_top_level)
                    .map(as_kind(TokenType::ReservedTopLevel))
                    .or_else(|| matched(&self.reserved_newline).map(as_kind(TokenType::ReservedNewLine)))
                    .or_else(|| {
                        matched(&self.reserved_top_level_no_indent).map(as_kind(TokenType::ReservedTopLevelNoIndent))
                    })
                    .or_else(|| matched(&self.reserved_plain).map(as_kind(TokenType::Reserved)))
            })
            .or_else(|| matched(&self.word).map(as_kind(TokenType::Word)))
            .or_else(|| matched(&self.operator).map(as_kind(TokenType::Operator)))
            .unwrap_or_else(|| (TokenType::Operator, rest.chars().next().map_or(1, char::len_utf8)))
    }
}

fn sort_by_length_desc<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut items: Vec<&str> = items.into_iter().collect();
    items.sort_by_key(|item| std::cmp::Reverse(item.chars().count()));
    items
}

fn operator_regex(operators: &[&str]) -> Regex {
    let operators: Vec<String> = sort_by_length_desc(operators.iter().copied())
        .into_iter()
        .map(regex::escape)
        .collect();
    Regex::new(&format!("^({}|.)", operators.join("|"))).unwrap()
}

fn line_comment_regex(types: &[&str]) -> Regex {
    let types: Vec<String> = types.iter().map(|t| regex::escape(t)).collect();
    Regex::new(&format!(r"(?s)^((?:{}).*?)(?:\r\n|\r|\n|$)", types.join("|"))).unwrap()
}

/// Keywords go into the pattern unescaped, as in the original: Spark's `NOW()` therefore matches `NOW`.
fn reserved_word_regex(words: &[&str]) -> Regex {
    if words.is_empty() {
        return Regex::new(r"^\b$").unwrap();
    }
    let pattern = sort_by_length_desc(words.iter().copied())
        .join("|")
        .replace(' ', r"\s+");
    regex::RegexBuilder::new(&format!(r"^({pattern})\b"))
        .case_insensitive(true)
        .size_limit(64 * 1024 * 1024)
        .build()
        .unwrap()
}

fn word_regex(special_chars: &[&str]) -> Regex {
    let special: String = special_chars.iter().map(|c| regex::escape(c)).collect();
    Regex::new(&format!(
        r"^([\p{{L}}\p{{M}}\p{{Nd}}\p{{Pc}}\p{{Cf}}\p{{Co}}{special}]+)"
    ))
    .unwrap()
}

fn string_pattern(string_type: &str) -> &'static str {
    match string_type {
        "``" => r"((`[^`]*($|`))+)",
        "{}" => r"((\{[^\}]*($|\}))+)",
        "[]" => r"((\[[^\]]*($|\]))(\][^\]]*($|\]))*)",
        "\"\"" => r#"(("[^"\\]*(?:\\.[^"\\]*)*("|$))+)"#,
        "''" => r"(('[^'\\]*(?:\\.[^'\\]*)*('|$))+)",
        "N''" => r"(N'[^'\\]*(?:\\.[^'\\]*)*('|$)('[^'\\]*(?:\\.[^'\\]*)*('|$))*)",
        "U&''" => r"((U&'[^'\\]*(?:\\.[^'\\]*)*('|$))+)",
        "U&\"\"" => r#"((U&"[^"\\]*(?:\\.[^"\\]*)*("|$))+)"#,
        "$$" => r"((?<tag>\$\w*\$)[\s\S]*?(?:\k<tag>|$))",
        other => unreachable!("unknown string type {other}"),
    }
}

fn string_regex(string_types: &[&str]) -> fancy_regex::Regex {
    let patterns: Vec<&str> = string_types.iter().map(|t| string_pattern(t)).collect();
    fancy_regex::Regex::new(&format!("^({})", patterns.join("|"))).unwrap()
}

fn placeholder_regex(types: &[char], pattern: &str) -> Option<Regex> {
    if types.is_empty() {
        return None;
    }
    let types: Vec<String> = types.iter().map(|t| regex::escape(&t.to_string())).collect();
    Some(Regex::new(&format!("^((?:{})(?:{pattern}))", types.join("|"))).unwrap())
}

fn paren_regex(parens: &[&str]) -> Regex {
    let parens: Vec<String> = parens
        .iter()
        .map(|p| {
            if p.chars().count() == 1 {
                regex::escape(p)
            } else {
                format!(r"\b{p}\b")
            }
        })
        .collect();
    regex::RegexBuilder::new(&format!("^({})", parens.join("|")))
        .case_insensitive(true)
        .build()
        .unwrap()
}
