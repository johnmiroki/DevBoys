//! Conversion between a JSON document and the JSON string literal holding it, as
//! `JSON.stringify(JSON.stringify(document))` and `JSON.parse(literal)` do in JavaScript. The document is
//! minified as written, so numbers, string escapes and duplicate keys stay as the user typed them where
//! JavaScript would normalize them (`1.0` -> `1`, `"\u0041"` -> `"A"`, last duplicate wins).

use serde::de::IgnoredAny;

#[derive(Debug, PartialEq)]
pub enum JsonStringError {
    InvalidDocument(String),
    InvalidLiteral(String),
}

pub fn stringify(document: &str) -> Result<String, JsonStringError> {
    serde_json::from_str::<IgnoredAny>(document).map_err(|e| JsonStringError::InvalidDocument(e.to_string()))?;
    let minified = minify(document);
    Ok(serde_json::to_string(&minified).expect("a string always serializes"))
}

/// Reads a JSON string literal, with or without its surrounding quotes. When the string holds a JSON
/// document, the document is indented with two spaces like `JSON.stringify(value, null, 2)`.
pub fn parse(literal: &str) -> Result<String, JsonStringError> {
    let trimmed = literal.trim();
    let text = if trimmed.starts_with('"') {
        serde_json::from_str::<String>(trimmed)
    } else {
        serde_json::from_str::<String>(&format!("\"{trimmed}\""))
    }
    .map_err(|e| JsonStringError::InvalidLiteral(e.to_string()))?;
    if serde_json::from_str::<IgnoredAny>(&text).is_ok() {
        Ok(indent(&minify(&text)))
    } else {
        Ok(text)
    }
}

fn minify(document: &str) -> String {
    let mut minified = String::with_capacity(document.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in document.chars() {
        if in_string {
            minified.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            ' ' | '\t' | '\n' | '\r' => {}
            '"' => {
                in_string = true;
                minified.push(c);
            }
            _ => minified.push(c),
        }
    }
    minified
}

fn indent(minified: &str) -> String {
    fn new_line(out: &mut String, depth: usize) {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    }

    let mut out = String::with_capacity(minified.len() * 2);
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = minified.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '{' | '[' => {
                out.push(c);
                if let Some(&close @ ('}' | ']')) = chars.peek() {
                    out.push(close);
                    chars.next();
                } else {
                    depth += 1;
                    new_line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                new_line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                new_line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected values are the output of node 22:
    /// `JSON.stringify(JSON.stringify(JSON.parse(input)))`.
    #[test]
    fn stringify_matches_node() {
        for (input, expected) in [
            (r#"{"test" : "123"}"#, r#""{\"test\":\"123\"}""#),
            (r#"[1, "x", {"k": [ ]}, {}]"#, r#""[1,\"x\",{\"k\":[]},{}]""#),
            (r#""\u001f\b""#, r#""\"\\u001f\\b\"""#),
            (
                "{\n\t\"a b\": \"c \\\" d\",\r\n \"e\": [true, false, null, -1.5]\n}",
                r#""{\"a b\":\"c \\\" d\",\"e\":[true,false,null,-1.5]}""#,
            ),
            (r#""é😀 \\""#, r#""\"é😀 \\\\\"""#),
        ] {
            assert_eq!(stringify(input).unwrap(), expected, "{input}");
        }
    }

    #[test]
    fn stringify_keeps_numbers_escapes_and_duplicate_keys_as_written() {
        assert_eq!(
            stringify(r#"{"a": 1.0, "b": 1e3, "a": 9007199254740993, "s": "\u0041\/"}"#).unwrap(),
            r#""{\"a\":1.0,\"b\":1e3,\"a\":9007199254740993,\"s\":\"\\u0041\\/\"}""#
        );
    }

    #[test]
    fn stringify_rejects_invalid_json() {
        for input in ["{test: \"123\"}", "[1,]", "{} {}", ""] {
            assert!(
                matches!(stringify(input), Err(JsonStringError::InvalidDocument(_))),
                "{input}"
            );
        }
    }

    /// Expected values are the output of node 22: `JSON.stringify(JSON.parse(JSON.parse(input)), null, 2)`.
    #[test]
    fn parse_indents_like_node() {
        let input = r#""{\"a\":[1,{\"b\":{}},[]],\"c\":\"x\"}""#;
        let expected = "{\n  \"a\": [\n    1,\n    {\n      \"b\": {}\n    },\n    []\n  ],\n  \"c\": \"x\"\n}";
        assert_eq!(parse(input).unwrap(), expected);
        assert_eq!(
            parse(r#""[\"a,b\",\"{c}\",\"d:\\\"e\"]""#).unwrap(),
            "[\n  \"a,b\",\n  \"{c}\",\n  \"d:\\\"e\"\n]"
        );
    }

    #[test]
    fn parse_accepts_unquoted_content_and_plain_strings() {
        assert_eq!(parse(r#"{\"test\":\"123\"}"#).unwrap(), "{\n  \"test\": \"123\"\n}");
        assert_eq!(parse(r#""line\nbreak""#).unwrap(), "line\nbreak");
        assert_eq!(parse(r#""42""#).unwrap(), "42");
    }

    #[test]
    fn parse_rejects_invalid_literals() {
        for input in [r#""unterminated"#, r#""bad \x escape""#, "\"a\" \"b\""] {
            assert!(
                matches!(parse(input), Err(JsonStringError::InvalidLiteral(_))),
                "{input}"
            );
        }
    }

    #[test]
    fn round_trips() {
        let document = "{\n  \"k\": [\n    \"v\\n\",\n    2\n  ]\n}";
        assert_eq!(parse(&stringify(document).unwrap()).unwrap(), document);
    }
}
