use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, data_types, unknown_operation};
use fancy_regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "RegExTester",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0113}'),
        strings: "RegExTester",
        accepted_data_types: &[data_types::TEXT],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "match" => call(payload, |r: MatchRequest| Ok(run_match(&r))),
        _ => unknown_operation(op),
    }
}

/// The options of the original tool, named after .NET's `RegexOptions`.
/// With `ecmaScript` on, the original disables `ignoreWhitespace`, `singleline` and `rightToLeft`,
/// so they are ignored here too.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchRequest {
    pub pattern: String,
    pub text: String,
    #[serde(default = "default_true")]
    pub all_matches: bool,
    pub ecma_script: bool,
    pub culture_invariant: bool,
    pub ignore_case: bool,
    pub ignore_whitespace: bool,
    pub singleline: bool,
    pub multiline: bool,
    pub right_to_left: bool,
}

fn default_true() -> bool {
    true
}

/// Offsets (`start`, `end`, `length`) count UTF-16 code units, like .NET's `Capture.Index`
/// and Monaco's `model.getPositionAt`.
#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchResponse {
    pub spans: Vec<HighlightSpan>,
    pub rows: Vec<MatchRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HighlightColor {
    Blue,
    Green,
    Red,
    Yellow,
    Purple,
    Teal,
}

const GROUP_COLORS: [HighlightColor; 5] = [
    HighlightColor::Green,
    HighlightColor::Red,
    HighlightColor::Yellow,
    HighlightColor::Purple,
    HighlightColor::Teal,
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightSpan {
    pub start: usize,
    pub length: usize,
    pub color: HighlightColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    Match,
    Group,
}

/// One line of the match information grid. The UI shows `MatchNamePrefix` + `name` for a match
/// (`Match 1`) and `MatchGroupPrefix` + `name` for a group (`Group 1`, `Group year`),
/// the location as `start-end`, and `value`. Selecting a row selects `start..end` in the text.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRow {
    pub kind: RowKind,
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub value: String,
}

pub fn run_match(request: &MatchRequest) -> MatchResponse {
    match find_matches(request) {
        Ok(response) => response,
        Err(error) => MatchResponse {
            error: Some(error),
            ..MatchResponse::default()
        },
    }
}

fn find_matches(request: &MatchRequest) -> Result<MatchResponse, String> {
    let regex = build_regex(request)?;
    let utf16 = Utf16Offsets::new(&request.text);
    let groups = dotnet_group_order(&regex);

    let text = request.text.as_str();
    let mut matches = Vec::new();
    let mut position = 0;
    while position <= text.len() {
        let Some(captures) = regex.captures_from_pos(text, position).map_err(|e| e.to_string())? else {
            break;
        };
        let whole = captures.get(0).expect("group 0 is always set");
        // Like .NET, an empty match may directly follow a non-empty one; after an empty match
        // the scan moves one character on.
        position = if whole.start() == whole.end() {
            match text[whole.end()..].chars().next() {
                Some(c) => whole.end() + c.len_utf8(),
                None => text.len() + 1,
            }
        } else {
            whole.end()
        };
        matches.push(captures);
    }
    if request.right_to_left && !request.ecma_script {
        matches.reverse();
    }

    let mut response = MatchResponse::default();
    for (i, captures) in matches.iter().enumerate() {
        let whole = captures.get(0).expect("group 0 is always set");
        if !whole.as_str().is_empty() {
            let start = utf16.at(whole.start());
            let end = utf16.at(whole.end());
            response.spans.push(HighlightSpan {
                start,
                length: end - start,
                color: HighlightColor::Blue,
            });
            response.rows.push(MatchRow {
                kind: RowKind::Match,
                name: (i + 1).to_string(),
                start,
                end,
                value: whole.as_str().to_owned(),
            });

            for (j, (index, name)) in groups.iter().enumerate() {
                let Some(group) = captures.get(*index).filter(|g| !g.as_str().is_empty()) else {
                    continue;
                };
                let start = utf16.at(group.start());
                let end = utf16.at(group.end());
                response.spans.push(HighlightSpan {
                    start,
                    length: end - start,
                    color: GROUP_COLORS[j % GROUP_COLORS.len()],
                });
                response.rows.push(MatchRow {
                    kind: RowKind::Group,
                    name: name.clone(),
                    start,
                    end,
                    value: group.as_str().to_owned(),
                });
            }
        }
        if !request.all_matches {
            break;
        }
    }
    Ok(response)
}

fn build_regex(request: &MatchRequest) -> Result<Regex, String> {
    let ecma_script = request.ecma_script;
    let translated = translate_pattern(&request.pattern, request);
    RegexBuilder::new(&translated)
        .case_insensitive(request.ignore_case)
        .multi_line(request.multiline)
        .ignore_whitespace(request.ignore_whitespace && !ecma_script)
        .dot_matches_new_line(request.singleline && !ecma_script)
        .build()
        .map_err(|e| e.to_string())
}

/// .NET numbers unnamed groups first, left to right, then named groups. Returns the engine's
/// group index with the name .NET gives the group, in .NET's order.
fn dotnet_group_order(regex: &Regex) -> Vec<(usize, String)> {
    let names: Vec<Option<&str>> = regex.capture_names().collect();
    let unnamed = names
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, name)| name.is_none())
        .enumerate()
        .map(|(number, (index, _))| (index, (number + 1).to_string()));
    let named = names
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(index, name)| name.map(|name| (index, name.to_owned())));
    unnamed.chain(named).collect()
}

const ECMA_WORD: &str = "A-Za-z0-9_";
const ECMA_DIGIT: &str = "0-9";
const ECMA_SPACE: &str = " \\f\\n\\r\\t\\x0B";

/// Rewrites the .NET constructs that fancy-regex spells differently or does not have:
/// `$` and `\Z` (which also match before a final newline), `(?'name'…)` and `\k'name'`,
/// a literal `[` inside a class, class subtraction `[a-z-[aeiou]]`, ASCII-only `\w\d\s` in ECMAScript mode, and whitespace inside
/// classes, which .NET keeps under `IgnorePatternWhitespace`.
pub fn translate_pattern(pattern: &str, request: &MatchRequest) -> String {
    let ecma_script = request.ecma_script;
    let ignore_whitespace = request.ignore_whitespace && !ecma_script;
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut class_depth = 0usize;
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let in_class = class_depth > 0;
        if c == '\\' {
            let Some(&next) = chars.get(i + 1) else {
                out.push('\\');
                break;
            };
            i += 2;
            if ecma_script && let Some(set) = ecma_class(next, in_class) {
                out.push_str(&set);
                continue;
            }
            if !in_class && next == 'Z' {
                out.push_str(r"(?=\n?\z)");
                continue;
            }
            if !in_class
                && next == 'k'
                && chars.get(i) == Some(&'\'')
                && let Some(len) = quoted_name_length(&chars[i + 1..])
            {
                out.push_str("\\k<");
                out.extend(&chars[i + 1..i + 1 + len]);
                out.push('>');
                i += len + 2;
                continue;
            }
            out.push('\\');
            out.push(next);
            continue;
        }

        if in_class {
            match c {
                ']' => class_depth -= 1,
                '-' if chars.get(i + 1) == Some(&'[') => {
                    out.push_str("--");
                    class_depth += 1;
                    i = open_class(&chars, i + 1, &mut out);
                    continue;
                }
                '[' => {
                    out.push_str("\\[");
                    i += 1;
                    continue;
                }
                '&' | '~' if chars.get(i + 1) == Some(&c) => {
                    out.push(c);
                    out.push('\\');
                    out.push(c);
                    i += 2;
                    continue;
                }
                ' ' | '#' if ignore_whitespace => {
                    out.push('\\');
                    out.push(c);
                    i += 1;
                    continue;
                }
                _ => {}
            }
            out.push(c);
            i += 1;
            continue;
        }

        match c {
            '[' => {
                class_depth = 1;
                i = open_class(&chars, i, &mut out);
                continue;
            }
            '$' if !request.multiline => out.push_str(r"(?=\n?\z)"),
            '(' if chars.get(i + 1) == Some(&'?') && chars.get(i + 2) == Some(&'\'') => {
                if let Some(len) = quoted_name_length(&chars[i + 3..]) {
                    out.push_str("(?<");
                    out.extend(&chars[i + 3..i + 3 + len]);
                    out.push('>');
                    i += len + 4;
                    continue;
                }
                out.push(c);
            }
            '#' if ignore_whitespace => {
                while i < chars.len() && chars[i] != '\n' {
                    out.push(chars[i]);
                    i += 1;
                }
                continue;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// Writes the `[` at `chars[i]`, an optional `^` and a leading `]` (a literal in .NET),
/// and returns the index after them.
fn open_class(chars: &[char], mut i: usize, out: &mut String) -> usize {
    out.push('[');
    i += 1;
    if chars.get(i) == Some(&'^') {
        out.push('^');
        i += 1;
    }
    if chars.get(i) == Some(&']') {
        out.push_str("\\]");
        i += 1;
    }
    i
}

fn quoted_name_length(chars: &[char]) -> Option<usize> {
    let len = chars.iter().position(|&c| c == '\'')?;
    (len > 0 && chars[..len].iter().all(|c| c.is_alphanumeric() || *c == '_')).then_some(len)
}

fn ecma_class(escape: char, in_class: bool) -> Option<String> {
    let set = match escape.to_ascii_lowercase() {
        'w' => ECMA_WORD,
        'd' => ECMA_DIGIT,
        's' => ECMA_SPACE,
        _ => return None,
    };
    let negated = escape.is_ascii_uppercase();
    Some(match (negated, in_class) {
        (false, true) => set.to_owned(),
        (false, false) => format!("[{set}]"),
        (true, _) => format!("[^{set}]"),
    })
}

struct Utf16Offsets {
    by_byte: Vec<usize>,
}

impl Utf16Offsets {
    fn new(text: &str) -> Self {
        let mut by_byte = vec![0; text.len() + 1];
        let mut units = 0;
        for (byte, c) in text.char_indices() {
            by_byte[byte] = units;
            units += c.len_utf16();
        }
        by_byte[text.len()] = units;
        Utf16Offsets { by_byte }
    }

    fn at(&self, byte: usize) -> usize {
        self.by_byte[byte]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(pattern: &str, text: &str) -> MatchRequest {
        MatchRequest {
            pattern: pattern.into(),
            text: text.into(),
            all_matches: true,
            ..MatchRequest::default()
        }
    }

    fn row(kind: RowKind, name: &str, start: usize, end: usize, value: &str) -> MatchRow {
        MatchRow {
            kind,
            name: name.into(),
            start,
            end,
            value: value.into(),
        }
    }

    #[test]
    fn lists_matches_and_groups() {
        let response = run_match(&request(r"(\d+)-(?<word>[a-z]+)", "12-ab 345-cd"));
        assert_eq!(response.error, None);
        assert_eq!(
            response.rows,
            vec![
                row(RowKind::Match, "1", 0, 5, "12-ab"),
                row(RowKind::Group, "1", 0, 2, "12"),
                row(RowKind::Group, "word", 3, 5, "ab"),
                row(RowKind::Match, "2", 6, 12, "345-cd"),
                row(RowKind::Group, "1", 6, 9, "345"),
                row(RowKind::Group, "word", 10, 12, "cd"),
            ]
        );
        assert_eq!(
            response.spans[..3],
            [
                HighlightSpan {
                    start: 0,
                    length: 5,
                    color: HighlightColor::Blue
                },
                HighlightSpan {
                    start: 0,
                    length: 2,
                    color: HighlightColor::Green
                },
                HighlightSpan {
                    start: 3,
                    length: 2,
                    color: HighlightColor::Red
                },
            ]
        );
    }

    #[test]
    fn numbers_unnamed_groups_before_named_ones() {
        let response = run_match(&request(r"(?<first>a)(b)(?<third>c)(d)", "abcd"));
        let names: Vec<&str> = response.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["1", "1", "2", "first", "third"]);
        let values: Vec<&str> = response.rows.iter().map(|r| r.value.as_str()).collect();
        assert_eq!(values, ["abcd", "b", "d", "a", "c"]);
    }

    #[test]
    fn group_colors_cycle_after_five_groups() {
        let response = run_match(&request("(a)(b)(c)(d)(e)(f)", "abcdef"));
        let colors: Vec<HighlightColor> = response.spans.iter().map(|s| s.color).collect();
        assert_eq!(
            colors,
            [
                HighlightColor::Blue,
                HighlightColor::Green,
                HighlightColor::Red,
                HighlightColor::Yellow,
                HighlightColor::Purple,
                HighlightColor::Teal,
                HighlightColor::Green,
            ]
        );
    }

    #[test]
    fn offsets_are_utf16_code_units() {
        let response = run_match(&request("b+", "a😀é bb"));
        assert_eq!(response.rows, vec![row(RowKind::Match, "1", 5, 7, "bb")]);
        assert_eq!(response.spans[0].start, 5);
        assert_eq!(response.spans[0].length, 2);
    }

    #[test]
    fn empty_matches_are_skipped_but_counted() {
        let response = run_match(&request("x*", "axb"));
        assert_eq!(response.rows, vec![row(RowKind::Match, "2", 1, 2, "x")]);
        let response = run_match(&request("x*", "axbx"));
        assert_eq!(
            response.rows,
            vec![row(RowKind::Match, "2", 1, 2, "x"), row(RowKind::Match, "4", 3, 4, "x")]
        );
        let names: Vec<String> = run_match(&request("a?", "😀a"))
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, ["2"]);
    }

    #[test]
    fn class_subtraction() {
        let values: Vec<String> = run_match(&request("[a-z-[aeiou]]+", "hello"))
            .rows
            .into_iter()
            .map(|r| r.value)
            .collect();
        assert_eq!(values, ["h", "ll"]);
    }

    #[test]
    fn first_match_only_when_all_matches_is_off() {
        let mut req = request(r"\d", "1 2 3");
        req.all_matches = false;
        assert_eq!(run_match(&req).rows, vec![row(RowKind::Match, "1", 0, 1, "1")]);

        req.pattern = "x*".into();
        req.text = "ax".into();
        assert!(run_match(&req).rows.is_empty());
    }

    #[test]
    fn unparticipating_groups_are_skipped() {
        let response = run_match(&request("(a)|(b)", "b"));
        assert_eq!(
            response.rows,
            vec![row(RowKind::Match, "1", 0, 1, "b"), row(RowKind::Group, "2", 0, 1, "b")]
        );
        assert_eq!(response.spans[1].color, HighlightColor::Red);
    }

    #[test]
    fn options_map_to_engine_flags() {
        let mut req = request("^b.c$", "a\nB\nc\nb\nc");
        assert!(run_match(&req).rows.is_empty());
        req.ignore_case = true;
        req.multiline = true;
        req.singleline = true;
        let values: Vec<String> = run_match(&req).rows.into_iter().map(|r| r.value).collect();
        assert_eq!(values, ["B\nc", "b\nc"]);

        let mut req = request("a b # comment", "ab");
        req.ignore_whitespace = true;
        assert_eq!(run_match(&req).rows.len(), 1);
    }

    #[test]
    fn dollar_matches_before_final_newline_like_dotnet() {
        assert_eq!(run_match(&request("c$", "abc\n")).rows.len(), 1);
        assert_eq!(run_match(&request(r"c\Z", "abc\n")).rows.len(), 1);
        assert_eq!(run_match(&request(r"c\z", "abc\n")).rows.len(), 0);
        assert_eq!(run_match(&request("[$]", "a$")).rows.len(), 1);
    }

    #[test]
    fn dotnet_named_group_syntax() {
        let response = run_match(&request(r"(?'x'a)\k'x'", "aa"));
        assert_eq!(
            response.rows,
            vec![
                row(RowKind::Match, "1", 0, 2, "aa"),
                row(RowKind::Group, "x", 0, 1, "a")
            ]
        );
        assert_eq!(run_match(&request(r"(?<x>a)\k<x>", "aa")).rows.len(), 2);
    }

    #[test]
    fn backreferences_and_lookaround() {
        assert_eq!(run_match(&request(r"(\w)\1", "abbc")).rows[0].value, "bb");
        assert_eq!(run_match(&request(r"(?<=a)b(?!c)", "abc ab")).rows[0].start, 5);
    }

    #[test]
    fn literal_bracket_in_class() {
        assert_eq!(run_match(&request("[[]", "a[")).rows[0].start, 1);
        assert_eq!(run_match(&request("[]a]+", "x]a")).rows[0].value, "]a");
    }

    #[test]
    fn ecma_script_classes_are_ascii() {
        let mut req = request(r"\w+", "é1");
        assert_eq!(run_match(&req).rows[0].value, "é1");
        req.ecma_script = true;
        assert_eq!(run_match(&req).rows[0].value, "1");
        req.pattern = r"[\d]+".into();
        req.text = "٣3".into();
        assert_eq!(run_match(&req).rows[0].value, "3");
    }

    #[test]
    fn right_to_left_reverses_match_order() {
        let mut req = request(r"\d+", "12 34");
        req.right_to_left = true;
        let values: Vec<String> = run_match(&req).rows.into_iter().map(|r| r.value).collect();
        assert_eq!(values, ["34", "12"]);
    }

    #[test]
    fn invalid_pattern_reports_error() {
        let response = run_match(&request("(a", "a"));
        assert!(response.error.is_some());
        assert!(response.rows.is_empty());
    }

    #[test]
    fn all_matches_defaults_to_true() {
        let response = invoke("match", serde_json::json!({"pattern": "b", "text": "bb"})).unwrap();
        assert_eq!(response["rows"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("match", serde_json::json!({"pattern": "b", "text": "ab"})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({
                "spans": [{"start": 1, "length": 1, "color": "blue"}],
                "rows": [{"kind": "match", "name": "1", "start": 1, "end": 2, "value": "b"}]
            })
        );
    }
}
