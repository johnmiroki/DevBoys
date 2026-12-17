use devtoys_api::Indentation;

use super::SqlLanguage;
use super::tokenizer::{Token, TokenType};

const INLINE_MAX_LENGTH: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatOptions {
    pub indentation: Indentation,
    pub uppercase: bool,
    pub lines_between_queries: usize,
    pub use_leading_comma: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        FormatOptions {
            indentation: Indentation::TwoSpaces,
            uppercase: false,
            lines_between_queries: 1,
            use_leading_comma: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndentType {
    TopLevel,
    BlockLevel,
}

pub(super) fn format_tokens(query: &str, tokens: &[Token], language: SqlLanguage, options: &FormatOptions) -> String {
    let mut formatter = Formatter {
        query,
        tokens,
        language,
        options,
        output: String::new(),
        indent_types: Vec::new(),
        inline_level: 0,
        previous_reserved: None,
        index: 0,
    };
    formatter.run();
    formatter.output.trim().to_owned()
}

struct Formatter<'a> {
    query: &'a str,
    tokens: &'a [Token],
    language: SqlLanguage,
    options: &'a FormatOptions,
    output: String,
    indent_types: Vec<IndentType>,
    inline_level: usize,
    previous_reserved: Option<Token>,
    index: usize,
}

impl Formatter<'_> {
    fn run(&mut self) {
        for index in 0..self.tokens.len() {
            self.index = index;
            let token = self.token_override(self.tokens[index]);
            match token.kind {
                TokenType::LineComment => self.format_line_comment(token),
                TokenType::BlockComment => self.format_block_comment(token),
                TokenType::ReservedTopLevel => {
                    self.format_top_level_reserved_word(token);
                    self.previous_reserved = Some(token);
                }
                TokenType::ReservedTopLevelNoIndent => {
                    self.format_top_level_reserved_word_no_indent(token);
                    self.previous_reserved = Some(token);
                }
                TokenType::ReservedNewLine => {
                    self.format_newline_reserved_word(token);
                    self.previous_reserved = Some(token);
                }
                TokenType::Reserved => {
                    self.format_with_spaces(token);
                    self.previous_reserved = Some(token);
                }
                TokenType::OpenParen => self.format_opening_parenthesis(token),
                TokenType::CloseParen => self.format_closing_parenthesis(token),
                TokenType::Placeholder => self.format_with_spaces(token),
                _ if token.is_char(self.query, ',') => self.format_comma(token),
                _ if token.is_char(self.query, ':') => self.format_with_space_after(token),
                _ if token.is_char(self.query, '.') => self.format_without_spaces(token),
                _ if token.is_char(self.query, ';') => self.format_query_separator(token),
                _ => self.format_with_spaces(token),
            }
        }
    }

    fn token_override(&self, token: Token) -> Token {
        let query = self.query;
        match self.language {
            SqlLanguage::PlSql
                if token.is_set(query) && self.previous_reserved.is_some_and(|previous| previous.is_by(query)) =>
            {
                token.with_kind(TokenType::Reserved)
            }
            SqlLanguage::Spark
                if token.is_window(query)
                    && self
                        .look_ahead()
                        .is_some_and(|ahead| ahead.kind == TokenType::OpenParen) =>
            {
                token.with_kind(TokenType::Reserved)
            }
            SqlLanguage::Spark
                if token.is_end(query)
                    && self
                        .look_behind(1)
                        .is_some_and(|behind| behind.kind == TokenType::Operator && behind.is_char(query, '.')) =>
            {
                token.with_kind(TokenType::Word)
            }
            _ => token,
        }
    }

    fn look_behind(&self, n: usize) -> Option<Token> {
        self.index.checked_sub(n).map(|i| self.tokens[i])
    }

    fn look_ahead(&self) -> Option<Token> {
        self.tokens.get(self.index + 1).copied()
    }

    fn format_line_comment(&mut self, token: Token) {
        self.append_token(token);
        self.add_newline();
    }

    fn format_block_comment(&mut self, token: Token) {
        self.add_newline();
        let comment = self.indent_comment(token.text(self.query));
        self.output.push_str(&comment);
        self.add_newline();
    }

    fn indent_comment(&self, comment: &str) -> String {
        let replacement = format!("\n{} ", self.indent());
        let mut result = String::with_capacity(comment.len());
        let mut rest = comment;
        while let Some(newline) = rest.find('\n') {
            result.push_str(&rest[..newline]);
            result.push_str(&replacement);
            rest = rest[newline + 1..].trim_start_matches([' ', '\t']);
        }
        result.push_str(rest);
        result
    }

    fn format_top_level_reserved_word_no_indent(&mut self, token: Token) {
        self.decrease_top_level();
        self.add_newline();
        self.append_token(token);
        self.add_newline();
    }

    fn format_top_level_reserved_word(&mut self, token: Token) {
        self.decrease_top_level();
        self.add_newline();
        self.indent_types.push(IndentType::TopLevel);
        self.append_token(token);
        self.add_newline();
    }

    fn format_newline_reserved_word(&mut self, token: Token) {
        if token.is_and(self.query) && self.look_behind(2).is_some_and(|t| t.is_between(self.query)) {
            self.format_with_spaces(token);
            return;
        }
        self.add_newline();
        self.append_token(token);
        self.output.push(' ');
    }

    fn format_opening_parenthesis(&mut self, token: Token) {
        if token.preceding_whitespace_len == 0
            && self.look_behind(1).is_some_and(|behind| {
                !matches!(
                    behind.kind,
                    TokenType::OpenParen | TokenType::LineComment | TokenType::Operator
                ) && !behind.is_values(self.query)
            })
        {
            self.trim_space_end();
        }
        self.append_token(token);
        self.begin_inline_block_if_possible();
        if self.inline_level == 0 {
            self.indent_types.push(IndentType::BlockLevel);
            self.add_newline();
        }
    }

    fn format_closing_parenthesis(&mut self, token: Token) {
        if self.inline_level > 0 {
            self.inline_level -= 1;
            self.format_with_space_after(token);
        } else {
            self.decrease_block_level();
            self.add_newline();
            self.format_with_spaces(token);
        }
    }

    fn format_comma(&mut self, token: Token) {
        self.trim_space_end();
        if self.options.use_leading_comma {
            self.add_newline();
        }
        self.append_token(token);
        self.output.push(' ');
        if self.inline_level > 0
            || self
                .previous_reserved
                .is_some_and(|previous| previous.is_limit(self.query))
        {
            return;
        }
        if !self.options.use_leading_comma {
            self.add_newline();
        }
    }

    fn format_with_space_after(&mut self, token: Token) {
        self.trim_space_end();
        self.append_token(token);
        self.output.push(' ');
    }

    fn format_without_spaces(&mut self, token: Token) {
        self.trim_space_end();
        self.append_token(token);
    }

    fn format_with_spaces(&mut self, token: Token) {
        self.append_token(token);
        self.output.push(' ');
    }

    fn format_query_separator(&mut self, token: Token) {
        self.indent_types.clear();
        self.trim_space_end();
        self.append_token(token);
        for _ in 0..self.options.lines_between_queries {
            self.output.push('\n');
        }
    }

    fn append_token(&mut self, token: Token) {
        let text = token.text(self.query);
        let uppercase = self.options.uppercase
            && matches!(
                token.kind,
                TokenType::Reserved
                    | TokenType::ReservedTopLevel
                    | TokenType::ReservedTopLevelNoIndent
                    | TokenType::ReservedNewLine
                    | TokenType::OpenParen
                    | TokenType::CloseParen
            );
        if uppercase {
            self.output.extend(text.chars().map(to_upper_char));
        } else {
            self.output.push_str(text);
        }
    }

    fn add_newline(&mut self) {
        self.trim_space_end();
        if !self.output.is_empty() && !self.output.ends_with('\n') {
            self.output.push('\n');
        }
        let indent = self.indent();
        self.output.push_str(&indent);
    }

    fn trim_space_end(&mut self) {
        let trimmed = self.output.trim_end_matches(' ').len();
        self.output.truncate(trimmed);
    }

    fn indent(&self) -> String {
        self.options.indentation.unit().repeat(self.indent_types.len())
    }

    fn decrease_top_level(&mut self) {
        if self.indent_types.last() == Some(&IndentType::TopLevel) {
            self.indent_types.pop();
        }
    }

    fn decrease_block_level(&mut self) {
        while let Some(kind) = self.indent_types.pop() {
            if kind != IndentType::TopLevel {
                break;
            }
        }
    }

    fn begin_inline_block_if_possible(&mut self) {
        if self.inline_level == 0 && self.is_inline_block() {
            self.inline_level = 1;
        } else if self.inline_level > 0 {
            self.inline_level += 1;
        }
    }

    /// Mirrors the original, whose check for `;` inside the block looks at the opening parenthesis
    /// instead of the scanned token, so a semicolon never prevents an inline block.
    fn is_inline_block(&self) -> bool {
        let mut length = 0;
        let mut level = 0i32;
        for token in &self.tokens[self.index..] {
            length += token.text(self.query).encode_utf16().count();
            if length > INLINE_MAX_LENGTH {
                return false;
            }
            match token.kind {
                TokenType::OpenParen => level += 1,
                TokenType::CloseParen => {
                    level -= 1;
                    if level == 0 {
                        return true;
                    }
                }
                _ => {}
            }
            if matches!(
                token.kind,
                TokenType::ReservedTopLevel | TokenType::ReservedNewLine | TokenType::BlockComment
            ) {
                return false;
            }
        }
        false
    }
}

fn to_upper_char(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}
