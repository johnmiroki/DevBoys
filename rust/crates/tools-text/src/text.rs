//! Character and line helpers that reproduce the .NET semantics the original tools rely on.

use unicode_general_category::{GeneralCategory, get_general_category};

/// .NET `Environment.NewLine`.
pub(crate) const NEW_LINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// .NET `char.IsLetterOrDigit`: categories L* and Nd.
pub(crate) fn is_letter_or_digit(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
            | GeneralCategory::DecimalNumber
    )
}

/// .NET `char.IsPunctuation`: categories P*.
pub(crate) fn is_punctuation(c: char) -> bool {
    matches!(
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

/// .NET `char.ToUpperInvariant` maps one character to one character, so mappings that
/// expand (such as `ß` to `SS`) leave the character unchanged.
pub(crate) fn to_upper(c: char) -> char {
    let mut mapped = c.to_uppercase();
    match (mapped.next(), mapped.next()) {
        (Some(upper), None) => upper,
        _ => c,
    }
}

pub(crate) fn to_lower(c: char) -> char {
    let mut mapped = c.to_lowercase();
    match (mapped.next(), mapped.next()) {
        (Some(lower), None) => lower,
        _ => c,
    }
}

pub(crate) fn to_upper_str(text: &str) -> String {
    text.chars().map(to_upper).collect()
}

pub(crate) fn to_lower_str(text: &str) -> String {
    text.chars().map(to_lower).collect()
}

/// Splits like .NET `MemoryExtensions.EnumerateLines`: on CR, LF, CRLF, FF, NEL, LS and PS,
/// keeping the empty line that follows a trailing line break.
pub(crate) fn to_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '\r' | '\n' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            lines.push(&text[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
                chars.next();
                end += 1;
            }
            start = end;
        }
    }
    lines.push(&text[start..]);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_lines_like_dotnet() {
        for (input, expected) in [
            ("", vec![""]),
            ("hello", vec!["hello"]),
            ("hello\r", vec!["hello", ""]),
            ("hello\n", vec!["hello", ""]),
            ("hello\r\n", vec!["hello", ""]),
            ("hello\n\r", vec!["hello", "", ""]),
            ("hello\nworld\rhi", vec!["hello", "world", "hi"]),
            ("hello \n world \r hi \r\n ", vec!["hello ", " world ", " hi ", " "]),
            ("a\u{2028}b\u{85}c", vec!["a", "b", "c"]),
        ] {
            assert_eq!(to_lines(input), expected, "{input:?}");
        }
    }

    #[test]
    fn case_mapping_is_one_to_one() {
        assert_eq!(to_upper_str("straße"), "STRAßE");
        assert_eq!(to_lower_str("ÉCOLE"), "école");
    }

    #[test]
    fn categories_match_dotnet() {
        assert!(is_letter_or_digit('é'));
        assert!(is_letter_or_digit('7'));
        assert!(!is_letter_or_digit('_'));
        assert!(is_punctuation('.'));
        assert!(is_punctuation('_'));
        assert!(!is_punctuation('+'));
        assert!(!is_punctuation('$'));
    }
}
