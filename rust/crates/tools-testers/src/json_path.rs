use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tools_formatters::json_formatter::{self, DuplicateProperties};

mod jpath;

use jpath::Token;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JSONPathTester",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0108}'),
        strings: "JsonPathTester",
        accepted_data_types: &[data_types::JSON],
    },
    invoke,
};

pub const NO_MATCH_FOUND: &str = "NoMatchFound";

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "test" => call(payload, |r: TestRequest| Ok(test(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRequest {
    pub json: String,
    pub json_path: String,
}

/// Either the matched tokens as an indented JSON array, or the `NoMatchFound` resource key
/// when the path is blank or the JSON or the path cannot be parsed, as the original GUI does.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TestResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_key: Option<&'static str>,
}

pub fn test(request: &TestRequest) -> TestResponse {
    if request.json_path.trim().is_empty() {
        return no_match();
    }
    match test_json_path(&request.json, &request.json_path, false) {
        Ok(output) => TestResponse {
            output: Some(output),
            message_key: None,
        },
        Err(_) => no_match(),
    }
}

fn no_match() -> TestResponse {
    TestResponse {
        output: None,
        message_key: Some(NO_MATCH_FOUND),
    }
}

/// Selects the tokens matching `json_path` with Newtonsoft's SelectTokens and writes them like
/// `JsonConvert.SerializeObject(tokens, Formatting.Indented)`. The GUI reads the JSON with JToken.Parse, which
/// rejects trailing content; the CLI's JToken.LoadAsync stops after the first value.
pub fn test_json_path(json: &str, json_path: &str, allow_trailing: bool) -> Result<String, String> {
    let root = json_formatter::parse(json, allow_trailing, DuplicateProperties::ReplaceValue)?;
    let tokens = jpath::select_tokens(&root, json_path)?;
    if tokens.is_empty() {
        return Ok("[]".to_owned());
    }
    let mut out = String::from("[");
    for (i, token) in tokens.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("\n  ");
        match token {
            Token::Value(value) => json_formatter::write(value, Indentation::TwoSpaces, 1, &mut out),
            Token::Property(..) => {
                return Err(format!(
                    "Token PropertyName in state Array would result in an invalid JSON object. Path '[{i}]'."
                ));
            }
        }
    }
    out.push_str("\n]");
    Ok(out)
}

/// Test a JSONPath expression against JSON data.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The JSON text, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    json: String,
    /// The JSONPath expression, or a path to a file containing it.
    #[arg(short, long)]
    path: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let json = cli::read_input_text(&args.json)?;
    let path = cli::read_input_text(&args.path)?;
    if json.is_empty() || path.is_empty() {
        return Ok(-1);
    }
    match test_json_path(&json, &path, true) {
        Ok(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(message) => {
            eprintln!("{message}");
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_OBJECT: &str = include_str!("../testdata/json_path/sample-object.json");

    #[test]
    fn deep_nesting_is_an_error_not_a_stack_overflow() {
        assert!(test_json_path(&"[".repeat(100_000), "$", true).is_err());
        let nested_queries = format!("{}@.a{}", "$[?(@[?(".repeat(20_000), ")])]".repeat(20_000));
        assert!(test_json_path("[]", &nested_queries, true).is_err());
    }

    #[test]
    fn newtonsoft_select_tokens_semantics() {
        let json = r#"{"o": {"a": 1, "b": [10, 20, 30]}, "l": [{"p": 3, "q": null}, {"p": 1, "q": true}], "a": 9}"#;
        let select =
            |path: &str| test_json_path(json, path, true).map(|out| out.split_whitespace().collect::<String>());
        let cases = [
            (
                "$",
                r#"[{"o":{"a":1,"b":[10,20,30]},"l":[{"p":3,"q":null},{"p":1,"q":true}],"a":9}]"#,
            ),
            ("$.o.*", "[1,[10,20,30]]"),
            ("$.o.b.*", "[]"),
            ("$.o[*]", "[]"),
            ("$.o.b[*]", "[10,20,30]"),
            ("$..a", "[1,9]"),
            ("$..['a','p']", "[1,3,1,9]"),
            ("$.o['a','b'][1]", "[20]"),
            ("$.o.b[0,2]", "[10,30]"),
            ("$.o.b[-2:]", "[20,30]"),
            ("$.o.b[::-1]", "[30,20,10]"),
            ("$.l[?(@.p > '2')].p", "[3]"),
            ("$.l[?(@.q == null)].p", "[3]"),
            ("$.l[?(@.q)].p", "[3,1]"),
            ("$.l[?(@.p >= 1 && @.q == true || @.p == 3)].p", "[3,1]"),
            ("$.l[?(@.p == 1.0)].p", "[1]"),
            ("$.l[?(@.p === 1.0)].p", "[1]"),
            ("$.l[?(@.p != 3)].p", "[1]"),
            ("$..[?(@.p < 2)].q", "[true]"),
            ("$.l[?(@.p == $.a)]", "[]"),
            ("o.a", "[1]"),
        ];
        for (path, expected) in cases {
            assert_eq!(select(path).as_deref(), Ok(expected), "{path}");
        }
        assert!(select("$.o.b[-1]").is_err());
        assert!(select("$.o.b[::0]").is_err());
        assert!(
            select("$.o[?(@)]").is_err(),
            "properties cannot be written into the result array"
        );
    }

    #[test]
    fn scan_applies_only_to_the_member_after_the_double_dot() {
        let json = r#"{"x": {"a": {"b": 1, "c": {"b": 2}}}}"#;
        assert_eq!(test_json_path(json, "$..a['b']", true).as_deref(), Ok("[\n  1\n]"));
        let json = r#"{"book": [{"p": 1, "book": [{"p": 1}]}]}"#;
        assert_eq!(
            test_json_path(json, "$..book[?(@.p == 1)].p", true).as_deref(),
            Ok("[\n  1,\n  1\n]")
        );
    }

    #[test]
    fn alternating_and_or_is_limited_instead_of_overflowing_the_stack() {
        let filter = "@.a&&@.a||".repeat(100_000);
        assert!(test_json_path("[]", &format!("$[?({filter}@.a)]"), true).is_err());
        assert!(test_json_path("[{\"a\": 1}]", &format!("$[?({}@.a)]", "@.a&&@.a||".repeat(10)), true).is_ok());
    }

    #[test]
    fn duplicate_properties_and_trailing_content_follow_jtoken_parse() {
        assert_eq!(gui(r#"{"a": 1, "a": 2}"#, "$.a"), output("[\n  2\n]"));
        assert_eq!(gui(r#"{"a": 1} x"#, "$.a"), no_match());
        assert_eq!(gui(r#"{"a": 1} // note"#, "$.a"), output("[\n  1\n]"));
        assert_eq!(test_json_path(r#"{"a": 1} x"#, "$.a", true).as_deref(), Ok("[\n  1\n]"));
    }
    const SAMPLE_ARRAY: &str = include_str!("../testdata/json_path/sample-array.json");

    fn gui(json: &str, path: &str) -> TestResponse {
        test(&TestRequest {
            json: json.into(),
            json_path: path.into(),
        })
    }

    fn output(text: &str) -> TestResponse {
        TestResponse {
            output: Some(text.into()),
            message_key: None,
        }
    }

    #[test]
    fn gui_object() {
        assert_eq!(
            gui(SAMPLE_OBJECT, "$.phoneNumbers[:1].type"),
            output("[\n  \"iPhone\"\n]")
        );
    }

    #[test]
    fn gui_object_failed() {
        assert_eq!(gui(SAMPLE_OBJECT, "$.TEST"), output("[]"));
    }

    #[test]
    fn gui_array() {
        assert_eq!(gui(SAMPLE_ARRAY, "$[0].foo"), output("[\n  1\n]"));
    }

    #[test]
    fn gui_array_failed() {
        assert_eq!(gui(SAMPLE_ARRAY, "$[0].TEST"), output("[]"));
    }

    #[test]
    fn cli_cases() {
        for (json, path, expected) in [
            (SAMPLE_OBJECT, "$.phoneNumbers[:1].type", "[\n  \"iPhone\"\n]"),
            (SAMPLE_OBJECT, "$.TEST", "[]"),
            (SAMPLE_ARRAY, "$[0].foo", "[\n  1\n]"),
            (SAMPLE_ARRAY, "$[0].TEST", "[]"),
        ] {
            assert_eq!(test_json_path(json, path, true).as_deref(), Ok(expected), "{path}");
        }
    }

    #[test]
    fn helper_accepts_newtonsoft_path_without_root() {
        let json = r#"{"a": "asdf", "c" : 545, "b": 33, "array": [{"a": "asdf", "c" : 545, "b": 42, "array": []}]}"#;
        assert_eq!(test_json_path(json, "array.[0].b", true).as_deref(), Ok("[\n  42\n]"));
    }

    #[test]
    fn blank_path_or_invalid_input_reports_no_match() {
        assert_eq!(gui("", ""), no_match());
        assert_eq!(gui(SAMPLE_OBJECT, "  "), no_match());
        assert_eq!(gui("{ invalid", "$.a"), no_match());
        assert_eq!(gui(SAMPLE_OBJECT, "$[?"), no_match());
    }

    #[test]
    fn filter_expressions() {
        let json = r#"{"items": [{"n": 1, "name": "x"}, {"n": 5, "name": "y"}]}"#;
        assert_eq!(
            test_json_path(json, "$.items[?(@.n > 2)].name", true).as_deref(),
            Ok("[\n  \"y\"\n]")
        );
        assert_eq!(
            test_json_path(json, "$.items[?(@.name == 'x')].n", true).as_deref(),
            Ok("[\n  1\n]")
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("test", serde_json::json!({"json": "[1,2]", "jsonPath": "$[1]"})).unwrap();
        assert_eq!(response, serde_json::json!({"output": "[\n  2\n]"}));
        let response = invoke("test", serde_json::json!({"json": "[1,2]", "jsonPath": ""})).unwrap();
        assert_eq!(response, serde_json::json!({"messageKey": "NoMatchFound"}));
    }

    #[test]
    fn newtonsoft_member_names_and_regex_filter() {
        let json = r#"{"items": [{"first-name": "x", "@type": "t", "n": "abc"}], "a": {"0": "zero"}}"#;
        assert_eq!(
            test_json_path(json, "$.items[0].first-name", true).as_deref(),
            Ok("[\n  \"x\"\n]")
        );
        assert_eq!(
            test_json_path(json, "$.items[0].@type", true).as_deref(),
            Ok("[\n  \"t\"\n]")
        );
        assert_eq!(test_json_path(json, "$.a.0", true).as_deref(), Ok("[\n  \"zero\"\n]"));
        assert_eq!(
            test_json_path(json, "$.items[?(@.n =~ /^a/)].n", true).as_deref(),
            Ok("[\n  \"abc\"\n]")
        );
    }

    #[test]
    fn accepts_newtonsoft_lenient_json() {
        assert_eq!(gui("{'a':1, /*c*/ b:[1,2,],}", "$.a"), output("[\n  1\n]"));
    }

    #[test]
    fn numbers_are_written_like_newtonsoft() {
        assert_eq!(
            test_json_path(r#"{"big": 123456789012345678901234567890, "f": 1e20}"#, "$.*", true).as_deref(),
            Ok("[\n  123456789012345678901234567890,\n  1E+20\n]")
        );
    }
}
