use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonDiff",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E1DB}'),
        strings: "JsonDiff",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "compare" => call(payload, |r: CompareRequest| Ok(compare_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DiffOptions {
    /// Arrays are compared as multisets: an element only counts as missing when no equal element is left on the
    /// other side.
    pub ignore_array_order: bool,
    /// Only report keys and array elements missing on one side, and values that are a container on one side only;
    /// differing values are ignored (for translation files, whose values always differ).
    pub keys_only: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareRequest {
    pub left: String,
    pub right: String,
    #[serde(flatten)]
    pub options: DiffOptions,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompareResponse {
    pub differences: Vec<Difference>,
    /// The parser's message when the left document is not valid JSON.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DifferenceKind {
    OnlyInLeft,
    OnlyInRight,
    ValueChanged,
    TypeChanged,
}

/// `path` is an RFC 6901 JSON Pointer (`""` is the whole document). When array order is ignored, an element
/// found on one side only is pointed to by its index on that side. Values are compact JSON.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    pub kind: DifferenceKind,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_type: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_type: Option<&'static str>,
}

pub fn compare_request(request: &CompareRequest) -> CompareResponse {
    let left = serde_json::from_str::<Value>(&request.left);
    let right = serde_json::from_str::<Value>(&request.right);
    match (left, right) {
        (Ok(left), Ok(right)) => CompareResponse {
            differences: diff(&left, &right, request.options),
            ..CompareResponse::default()
        },
        (left, right) => CompareResponse {
            left_error: left.err().map(|e| e.to_string()),
            right_error: right.err().map(|e| e.to_string()),
            ..CompareResponse::default()
        },
    }
}

pub fn diff(left: &Value, right: &Value, options: DiffOptions) -> Vec<Difference> {
    let mut differences = Vec::new();
    diff_at(&mut String::new(), left, right, options, &mut differences);
    differences
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn is_container(value: &Value) -> bool {
    matches!(value, Value::Array(_) | Value::Object(_))
}

fn compact(value: &Value) -> String {
    serde_json::to_string(value).expect("a JSON value always serializes")
}

/// Appends a reference token, escaped as RFC 6901 section 3 requires (`~` as `~0`, then `/` as `~1`).
fn push_token(path: &mut String, token: &str) {
    path.push('/');
    path.push_str(&token.replace('~', "~0").replace('/', "~1"));
}

fn only_in(kind: DifferenceKind, path: String, value: &Value) -> Difference {
    let value = Some(compact(value));
    let (left_value, right_value) = match kind {
        DifferenceKind::OnlyInLeft => (value, None),
        _ => (None, value),
    };
    Difference {
        kind,
        path,
        left_value,
        right_value,
        left_type: None,
        right_type: None,
    }
}

fn diff_at(path: &mut String, left: &Value, right: &Value, options: DiffOptions, out: &mut Vec<Difference>) {
    match (left, right) {
        (Value::Object(left), Value::Object(right)) => diff_objects(path, left, right, options, out),
        (Value::Array(left), Value::Array(right)) if options.ignore_array_order => {
            diff_unordered(path, left, right, options, out)
        }
        (Value::Array(left), Value::Array(right)) => diff_ordered(path, left, right, options, out),
        _ if type_name(left) != type_name(right) => {
            if !options.keys_only || is_container(left) || is_container(right) {
                out.push(Difference {
                    kind: DifferenceKind::TypeChanged,
                    path: path.clone(),
                    left_value: Some(compact(left)),
                    right_value: Some(compact(right)),
                    left_type: Some(type_name(left)),
                    right_type: Some(type_name(right)),
                });
            }
        }
        _ if !options.keys_only && !equal(left, right, options) => out.push(Difference {
            kind: DifferenceKind::ValueChanged,
            path: path.clone(),
            left_value: Some(compact(left)),
            right_value: Some(compact(right)),
            left_type: None,
            right_type: None,
        }),
        _ => {}
    }
}

fn with_token(path: &mut String, token: &str, f: impl FnOnce(&mut String)) {
    let length = path.len();
    push_token(path, token);
    f(path);
    path.truncate(length);
}

fn diff_objects(
    path: &mut String,
    left: &Map<String, Value>,
    right: &Map<String, Value>,
    options: DiffOptions,
    out: &mut Vec<Difference>,
) {
    for (key, left_value) in left {
        with_token(path, key, |path| match right.get(key) {
            Some(right_value) => diff_at(path, left_value, right_value, options, out),
            None => out.push(only_in(DifferenceKind::OnlyInLeft, path.clone(), left_value)),
        });
    }
    for (key, right_value) in right.iter().filter(|(key, _)| !left.contains_key(*key)) {
        with_token(path, key, |path| {
            out.push(only_in(DifferenceKind::OnlyInRight, path.clone(), right_value))
        });
    }
}

fn diff_ordered(path: &mut String, left: &[Value], right: &[Value], options: DiffOptions, out: &mut Vec<Difference>) {
    for index in 0..left.len().max(right.len()) {
        with_token(path, &index.to_string(), |path| {
            match (left.get(index), right.get(index)) {
                (Some(left), Some(right)) => diff_at(path, left, right, options, out),
                (Some(left), None) => out.push(only_in(DifferenceKind::OnlyInLeft, path.clone(), left)),
                (None, Some(right)) => out.push(only_in(DifferenceKind::OnlyInRight, path.clone(), right)),
                (None, None) => unreachable!(),
            }
        });
    }
}

fn diff_unordered(path: &mut String, left: &[Value], right: &[Value], options: DiffOptions, out: &mut Vec<Difference>) {
    let mut matched = vec![false; right.len()];
    let mut unmatched_left = Vec::new();
    for (index, left_value) in left.iter().enumerate() {
        let partner = (0..right.len()).find(|&j| !matched[j] && equal(left_value, &right[j], options));
        match partner {
            Some(j) => matched[j] = true,
            None => unmatched_left.push(index),
        }
    }
    for index in unmatched_left {
        with_token(path, &index.to_string(), |path| {
            out.push(only_in(DifferenceKind::OnlyInLeft, path.clone(), &left[index]))
        });
    }
    for (index, right_value) in right.iter().enumerate().filter(|&(j, _)| !matched[j]) {
        with_token(path, &index.to_string(), |path| {
            out.push(only_in(DifferenceKind::OnlyInRight, path.clone(), right_value))
        });
    }
}

/// Deep equality under the diff's options. Numbers compare by value, so `1`, `1.0` and `1e0` are equal.
fn equal(left: &Value, right: &Value, options: DiffOptions) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => match (integer(a), integer(b)) {
            (Some(a), Some(b)) => a == b,
            _ => a.as_f64() == b.as_f64(),
        },
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            if options.ignore_array_order {
                let mut matched = vec![false; b.len()];
                a.iter().all(|x| {
                    (0..b.len())
                        .find(|&j| !matched[j] && equal(x, &b[j], options))
                        .map(|j| matched[j] = true)
                        .is_some()
                })
            } else {
                a.iter().zip(b).all(|(x, y)| equal(x, y, options))
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, x)| b.get(key).is_some_and(|y| equal(x, y, options)))
        }
        (Value::Array(_), Value::Array(_)) => false,
        _ if options.keys_only && !is_container(left) && !is_container(right) => true,
        _ => left == right,
    }
}

fn integer(number: &serde_json::Number) -> Option<i128> {
    number
        .as_i64()
        .map(i128::from)
        .or_else(|| number.as_u64().map(i128::from))
}

/// Compare two JSON documents by structure and print their differences as a JSON array.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The left JSON document, or a path to a file holding it ('-' reads stdin).
    #[arg(short, long, required = true)]
    left: String,
    /// The right JSON document, or a path to a file holding it ('-' reads stdin).
    #[arg(short, long, required = true)]
    right: String,
    /// Compare arrays as unordered collections of elements.
    #[arg(long = "ignoreArrayOrder", action = clap::ArgAction::SetTrue)]
    ignore_array_order: bool,
    /// Only report keys missing on one side (and container/value mismatches), not differing values.
    #[arg(long = "keysOnly", action = clap::ArgAction::SetTrue)]
    keys_only: bool,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

/// Prints `[{"kind","path","leftValue","rightValue",...}]` (`[]` when equal); exits with -1 only when a document is
/// not valid JSON.
pub fn run(args: Args) -> anyhow::Result<i32> {
    let response = compare_request(&CompareRequest {
        left: cli::read_input_text(&args.left)?,
        right: cli::read_input_text(&args.right)?,
        options: DiffOptions {
            ignore_array_order: args.ignore_array_order,
            keys_only: args.keys_only,
        },
    });
    if response.left_error.is_some() || response.right_error.is_some() {
        for (side, error) in [("left", &response.left_error), ("right", &response.right_error)] {
            if let Some(error) = error {
                eprintln!("{side}: {error}");
            }
        }
        return Ok(-1);
    }
    cli::write_output_text(
        &serde_json::to_string(&response.differences)?,
        args.output_file.as_deref(),
    )?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn paths(left: Value, right: Value, options: DiffOptions) -> Vec<(DifferenceKind, String)> {
        diff(&left, &right, options)
            .into_iter()
            .map(|d| (d.kind, d.path))
            .collect()
    }

    use DifferenceKind::*;

    /// The environment-config case of DevToys issue #1502: a key missing on one side and a slightly different value.
    #[test]
    fn reports_missing_keys_and_changed_values() {
        let left =
            json!({"ConnectionStrings": {"Db": "Server=prod;Port=5432"}, "Logging": {"Level": "Info"}, "Retries": 3});
        let right = json!({"ConnectionStrings": {"Db": "Server=prod;Port=5433"}, "Logging": {"Level": "Info", "Sink": "file"}, "FeatureX": true});
        let differences = diff(&left, &right, DiffOptions::default());
        assert_eq!(
            differences,
            vec![
                Difference {
                    kind: ValueChanged,
                    path: "/ConnectionStrings/Db".into(),
                    left_value: Some(r#""Server=prod;Port=5432""#.into()),
                    right_value: Some(r#""Server=prod;Port=5433""#.into()),
                    left_type: None,
                    right_type: None,
                },
                Difference {
                    kind: OnlyInRight,
                    path: "/Logging/Sink".into(),
                    left_value: None,
                    right_value: Some(r#""file""#.into()),
                    left_type: None,
                    right_type: None,
                },
                Difference {
                    kind: OnlyInLeft,
                    path: "/Retries".into(),
                    left_value: Some("3".into()),
                    right_value: None,
                    left_type: None,
                    right_type: None,
                },
                Difference {
                    kind: OnlyInRight,
                    path: "/FeatureX".into(),
                    left_value: None,
                    right_value: Some("true".into()),
                    left_type: None,
                    right_type: None,
                },
            ]
        );
    }

    /// The translation-file case of DevToys issue #566: values always differ, only missing keys matter.
    #[test]
    fn keys_only_lists_missing_translation_keys() {
        let en = json!({"menu": {"open": "Open", "save": "Save", "quit": "Quit"}, "title": "App"});
        let de = json!({"menu": {"open": "Öffnen", "save": "Speichern"}, "title": "Anwendung", "help": "Hilfe"});
        let options = DiffOptions {
            keys_only: true,
            ..DiffOptions::default()
        };
        assert_eq!(
            paths(en, de, options),
            [(OnlyInLeft, "/menu/quit".into()), (OnlyInRight, "/help".into())]
        );
        let options = DiffOptions {
            keys_only: true,
            ..DiffOptions::default()
        };
        assert_eq!(
            paths(json!({"a": "x", "b": 1}), json!({"a": {"x": 1}, "b": "1"}), options),
            [(TypeChanged, "/a".into())]
        );
    }

    #[test]
    fn reports_type_changes_with_both_types() {
        let differences = diff(&json!({"port": "8080"}), &json!({"port": 8080}), DiffOptions::default());
        assert_eq!(differences[0].kind, TypeChanged);
        assert_eq!(differences[0].left_type, Some("string"));
        assert_eq!(differences[0].right_type, Some("number"));
        assert_eq!(
            paths(json!([1]), json!({"0": 1}), DiffOptions::default()),
            [(TypeChanged, "".into())]
        );
        assert_eq!(
            paths(json!(null), json!(false), DiffOptions::default()),
            [(TypeChanged, "".into())]
        );
    }

    #[test]
    fn numbers_compare_by_value() {
        assert!(diff(&json!(1), &serde_json::from_str("1.0").unwrap(), DiffOptions::default()).is_empty());
        assert!(
            diff(
                &serde_json::from_str("1e2").unwrap(),
                &json!(100),
                DiffOptions::default()
            )
            .is_empty()
        );
        assert_eq!(
            paths(json!(1), json!(1.5), DiffOptions::default()),
            [(ValueChanged, "".into())]
        );
        assert_eq!(
            paths(json!(u64::MAX), json!(u64::MAX - 1), DiffOptions::default()),
            [(ValueChanged, "".into())]
        );
    }

    /// Escaped tokens are those of RFC 6901 section 5's example document (`"a/b"` -> `/a~1b`, `"m~n"` -> `/m~0n`,
    /// `""` -> `/`, `" "` -> `/ `).
    #[test]
    fn paths_are_rfc_6901_pointers() {
        let left = json!({"a/b": 1, "m~n": 8, "": 0, " ": 7, "c%d": 2, "foo": ["bar", "baz"]});
        let right = json!({"a/b": 2, "m~n": 9, "": 1, " ": 6, "c%d": 3, "foo": ["bar", "qux"]});
        let found: Vec<String> = diff(&left, &right, DiffOptions::default())
            .into_iter()
            .map(|d| d.path)
            .collect();
        assert_eq!(found, ["/a~1b", "/m~0n", "/", "/ ", "/c%d", "/foo/1"]);
        assert_eq!(
            paths(json!({"~1": 1}), json!({}), DiffOptions::default()),
            [(OnlyInLeft, "/~01".into())]
        );
    }

    #[test]
    fn ordered_arrays_compare_by_index() {
        assert_eq!(
            paths(json!([1, 2, 3]), json!([1, 3]), DiffOptions::default()),
            [(ValueChanged, "/1".into()), (OnlyInLeft, "/2".into())]
        );
        assert_eq!(
            paths(json!([]), json!([{}]), DiffOptions::default()),
            [(OnlyInRight, "/0".into())]
        );
    }

    #[test]
    fn ignoring_array_order_matches_equal_elements_anywhere() {
        let options = DiffOptions {
            ignore_array_order: true,
            ..DiffOptions::default()
        };
        assert!(diff(&json!([1, 2, 3]), &json!([3, 1, 2]), options).is_empty());
        assert!(
            diff(
                &json!({"a": [[1, 2], {"b": [3, 4]}]}),
                &json!({"a": [{"b": [4, 3]}, [2, 1]]}),
                options
            )
            .is_empty()
        );
        assert_eq!(
            paths(json!(["x", "y", "y"]), json!(["y", "z", "x"]), options),
            [(OnlyInLeft, "/2".into()), (OnlyInRight, "/1".into())]
        );
        assert_eq!(
            paths(json!([1, 2, 3]), json!([3, 1, 2]), DiffOptions::default()),
            [
                (ValueChanged, "/0".into()),
                (ValueChanged, "/1".into()),
                (ValueChanged, "/2".into())
            ]
        );
    }

    #[test]
    fn invoke_reports_parse_errors_per_side() {
        let response = invoke("compare", json!({"left": "{\"a\": 1}", "right": "{a: 1}"})).unwrap();
        assert_eq!(response["differences"], json!([]));
        assert!(response.get("leftError").is_none());
        assert!(
            response["rightError"]
                .as_str()
                .unwrap()
                .contains("key must be a string")
        );
        let response = invoke(
            "compare",
            json!({"left": "[1, 2]", "right": "[2, 1]", "ignoreArrayOrder": true}),
        )
        .unwrap();
        assert_eq!(response, json!({"differences": []}));
        let response = invoke("compare", json!({"left": "{\"a\": 1}", "right": "{\"a\": \"1\"}"})).unwrap();
        assert_eq!(
            response,
            json!({"differences": [{"kind": "typeChanged", "path": "/a", "leftValue": "1", "rightValue": "\"1\"", "leftType": "number", "rightType": "string"}]})
        );
    }
}
