use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json_path::JsonPath;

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
    match test_json_path(&request.json, &request.json_path) {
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

/// Selects the tokens matching `json_path` and returns them as an indented JSON array.
/// The error is the parser's message for invalid JSON or an invalid path.
pub fn test_json_path(json: &str, json_path: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let path = JsonPath::parse(&normalize_path(json_path)).map_err(|e| e.to_string())?;
    let nodes = path.query(&value).all();
    serde_json::to_string_pretty(&nodes).map_err(|e| e.to_string())
}

/// Newtonsoft.Json accepts paths without the `$` root and with a dot before a bracket
/// (`a.b`, `array.[0].b`, `['a'].['b']`); RFC 9535 requires `$` and forbids `.[`.
pub fn normalize_path(path: &str) -> String {
    let path = path.trim();
    let rooted = if path.starts_with('$') {
        path.to_owned()
    } else if path.starts_with('[') || path.starts_with('.') {
        format!("${path}")
    } else {
        format!("$.{path}")
    };

    let chars: Vec<char> = rooted.chars().collect();
    let mut normalized = String::with_capacity(rooted.len());
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                normalized.push(c);
                if c == '\\' && i + 1 < chars.len() {
                    normalized.push(chars[i + 1]);
                    i += 1;
                } else if c == q {
                    quote = None;
                }
            }
            None => {
                let single_dot_before_bracket =
                    c == '.' && chars.get(i + 1) == Some(&'[') && (i == 0 || chars[i - 1] != '.');
                if c == '\'' || c == '"' {
                    quote = Some(c);
                }
                if !single_dot_before_bracket {
                    normalized.push(c);
                }
            }
        }
        i += 1;
    }
    normalized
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
    match test_json_path(&json, &path) {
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
            assert_eq!(test_json_path(json, path).as_deref(), Ok(expected), "{path}");
        }
    }

    #[test]
    fn helper_accepts_newtonsoft_path_without_root() {
        let json = r#"{"a": "asdf", "c" : 545, "b": 33, "array": [{"a": "asdf", "c" : 545, "b": 42, "array": []}]}"#;
        assert_eq!(test_json_path(json, "array.[0].b").as_deref(), Ok("[\n  42\n]"));
    }

    #[test]
    fn blank_path_or_invalid_input_reports_no_match() {
        assert_eq!(gui("", ""), no_match());
        assert_eq!(gui(SAMPLE_OBJECT, "  "), no_match());
        assert_eq!(gui("{ invalid", "$.a"), no_match());
        assert_eq!(gui(SAMPLE_OBJECT, "$[?"), no_match());
    }

    #[test]
    fn normalizes_newtonsoft_paths() {
        for (input, expected) in [
            ("$.a.b", "$.a.b"),
            ("a.b", "$.a.b"),
            ("array.[0].b", "$.array[0].b"),
            ("['object'].['property']", "$['object']['property']"),
            ("..property", "$..property"),
            ("$..[0]", "$..[0]"),
            ("$['a.[b']", "$['a.[b']"),
        ] {
            assert_eq!(normalize_path(input), expected, "{input}");
        }
    }

    #[test]
    fn filter_expressions() {
        let json = r#"{"items": [{"n": 1, "name": "x"}, {"n": 5, "name": "y"}]}"#;
        assert_eq!(
            test_json_path(json, "$.items[?(@.n > 2)].name").as_deref(),
            Ok("[\n  \"y\"\n]")
        );
        assert_eq!(
            test_json_path(json, "$.items[?(@.name == 'x')].n").as_deref(),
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
}
