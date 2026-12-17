use super::tokenizer::{Token, TokenType};

/// Joins the tokens on one line: comments are dropped (Oracle `/*+ ... */` hints are kept), whitespace between
/// tokens becomes one space and disappears after `(`, before `)` and around `,` and `;`. Strings and quoted names are copied as
/// written; keywords keep their case.
pub(super) fn minify_tokens(query: &str, tokens: &[Token]) -> String {
    let mut out = String::with_capacity(query.len());
    let mut separated = false;
    let mut previous: Option<&str> = None;
    for token in tokens {
        let text = token.text(query);
        let is_hint = token.kind == TokenType::BlockComment && text.starts_with("/*+");
        if matches!(token.kind, TokenType::LineComment | TokenType::BlockComment) && !is_hint {
            separated = true;
            continue;
        }
        separated |= token.preceding_whitespace_len > 0;
        if separated && previous.is_some_and(|p| !matches!(p, "(" | "," | ";")) && !matches!(text, ")" | "," | ";") {
            out.push(' ');
        }
        match token.kind {
            TokenType::String | TokenType::BlockComment => out.push_str(text),
            _ => out.push_str(&text.split_whitespace().collect::<Vec<_>>().join(" ")),
        }
        previous = Some(text);
        separated = false;
    }
    out
}
