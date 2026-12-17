use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::json_text::{self, Json};
use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonTableConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F0D8}'),
        strings: "JsonTableConverter",
        accepted_data_types: &[data_types::JSON_ARRAY],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum CopyFormat {
    /// Tab separated values.
    Tsv,
    /// Comma separated values.
    Csv,
    /// Semicolon separated values (CSV French).
    Fsv,
}

impl CopyFormat {
    fn separator(self) -> &'static str {
        match self {
            CopyFormat::Tsv => "\t",
            CopyFormat::Csv => ",",
            CopyFormat::Fsv => ";",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertError {
    NotJsonArray,
    NoProperties,
}

impl ConvertError {
    fn name(self) -> &'static str {
        match self {
            ConvertError::NotJsonArray => "NotJsonArray",
            ConvertError::NoProperties => "NoProperties",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub headings: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// The table as separated values with a heading line. Values are not quoted, like the original.
    pub fn to_text(&self, format: CopyFormat) -> String {
        std::iter::once(&self.headings)
            .chain(&self.rows)
            .map(|line| line.join(format.separator()) + "\n")
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    /// When set, `text` holds the table in that format, for "Copy as" and "Save as".
    #[serde(default)]
    pub format: Option<CopyFormat>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub headings: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub text: String,
    /// Set when the input is not an array of objects with properties. Copy and save are then disabled.
    pub error: Option<Message>,
}

pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    match convert_from_json(&request.input) {
        Ok(table) => ConvertResponse {
            text: request.format.map(|format| table.to_text(format)).unwrap_or_default(),
            headings: table.headings,
            rows: table.rows,
            error: None,
        },
        Err(_) => ConvertResponse {
            headings: Vec::new(),
            rows: Vec::new(),
            text: String::new(),
            error: Some(Message::key("JsonError")),
        },
    }
}

/// Turns a JSON array of objects into a table: nested objects become `parent_child` columns
/// and arrays are dropped.
pub fn convert_from_json(text: &str) -> Result<Table, ConvertError> {
    let objects = parse_json_array(text).ok_or(ConvertError::NotJsonArray)?;
    let flattened: Vec<Vec<(String, Json)>> = objects.iter().map(|object| flatten_json_object(object)).collect();

    let mut headings: Vec<String> = Vec::new();
    for (key, _) in flattened.iter().flatten() {
        if !headings.contains(key) {
            headings.push(key.clone());
        }
    }
    if headings.is_empty() {
        return Err(ConvertError::NoProperties);
    }

    let rows = flattened
        .iter()
        .map(|object| {
            headings
                .iter()
                .map(|heading| {
                    object
                        .iter()
                        .find(|(key, _)| key == heading)
                        .map(|(_, value)| json_text::dotnet_scalar_text(value))
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect();
    Ok(Table { headings, rows })
}

fn parse_json_array(text: &str) -> Option<Vec<Vec<(String, Json)>>> {
    match json_text::parse_json(&json_text::strip_comments(text)).ok()? {
        Json::Array(items) => items
            .into_iter()
            .map(|item| match item {
                Json::Object(members) => Some(members),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// Nested objects become `parent_child` members and arrays are dropped. A flattened name that
/// repeats keeps its first position and its last value.
pub fn flatten_json_object(members: &[(String, Json)]) -> Vec<(String, Json)> {
    let mut flattened: Vec<(String, Json)> = Vec::new();
    let mut insert = |key: String, value: Json| match flattened.iter_mut().find(|(existing, _)| *existing == key) {
        Some(entry) => entry.1 = value,
        None => flattened.push((key, value)),
    };
    for (key, value) in members {
        match value {
            Json::Object(child) => {
                for (child_key, child_value) in flatten_json_object(child) {
                    insert(format!("{key}_{child_key}"), child_value);
                }
            }
            Json::Array(_) => {}
            scalar => insert(key.clone(), scalar.clone()),
        }
    }
    flattened
}

/// Convert a JSON array to tabular format, export to CSV or TSV.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Text or path to a file to convert from JSON ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File where the result should be persisted. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Select which format to output.
    #[arg(long, value_enum, ignore_case = true, default_value = "csv")]
    format: CopyFormat,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    match convert_from_json(&input) {
        Ok(table) => {
            cli::write_output_text(&table.to_text(args.format), args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{}", error.name());
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flatten(input: &str) -> Vec<(String, Json)> {
        let Json::Object(members) = json_text::parse_json(input).unwrap() else {
            panic!("not an object: {input}");
        };
        flatten_json_object(&members)
    }

    fn number(key: &str, text: &str) -> (String, Json) {
        (key.into(), Json::Number(text.into()))
    }

    #[test]
    fn flattens_objects() {
        assert_eq!(flatten(r#"{"a":{"b":{"c":1}}}"#), [number("a_b_c", "1")]);
        assert_eq!(flatten(r#"{"a":{"b":{"c":[]}}}"#), []);
        assert_eq!(
            flatten(r#"{"a":{"b":1,"c":{"d":2},"e":[3,4]},"f":[5,6]}"#),
            [number("a_b", "1"), number("a_c_d", "2")]
        );
        assert_eq!(
            flatten(r#"{"a_b":1,"a":{"b":2},"c":3,"c":4}"#),
            [number("a_b", "2"), number("c", "4")]
        );
    }

    #[test]
    fn builds_table_with_all_columns() {
        let table = convert_from_json(
            r#"[{"name": "a", "size": 1.5, "ok": true, "tags": ["x"]}, {"name": "b", "extra": {"x": null}}]"#,
        )
        .unwrap();
        assert_eq!(table.headings, ["name", "size", "ok", "extra_x"]);
        assert_eq!(table.rows, [vec!["a", "1.5", "True", ""], vec!["b", "", "", ""]]);
        assert_eq!(
            table.to_text(CopyFormat::Csv),
            "name,size,ok,extra_x\na,1.5,True,\nb,,,\n"
        );
        assert_eq!(
            table.to_text(CopyFormat::Tsv),
            "name\tsize\tok\textra_x\na\t1.5\tTrue\t\nb\t\t\t\n"
        );
        assert_eq!(
            table.to_text(CopyFormat::Fsv),
            "name;size;ok;extra_x\na;1.5;True;\nb;;;\n"
        );
    }

    #[test]
    fn rejects_other_json() {
        for input in ["", "{}", "[1, 2]", "[{}, 3]", "not json"] {
            assert_eq!(convert_from_json(input), Err(ConvertError::NotJsonArray), "{input}");
        }
        for input in ["[]", "[{}]", r#"[{"a": []}]"#] {
            assert_eq!(convert_from_json(input), Err(ConvertError::NoProperties), "{input}");
        }
    }

    #[test]
    fn accepts_comments() {
        let table = convert_from_json("[ // rows\n {\"a\": 1} ]").unwrap();
        assert_eq!(table.rows, [vec!["1"]]);
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("convert", serde_json::json!({"input": "[{\"a\": 1}]", "format": "fsv"})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"headings": ["a"], "rows": [["1"]], "text": "a\n1\n", "error": null})
        );
        let response = invoke("convert", serde_json::json!({"input": "{}"})).unwrap();
        assert_eq!(
            response["error"],
            serde_json::json!({"kind": "key", "key": "JsonError"})
        );
    }

    #[test]
    fn renders_scalars_like_newtonsoft() {
        let table = convert_from_json(r#"[{"b":true,"c":null,"h":1e15,"i":0.00001,"d":"x,y"}]"#).unwrap();
        assert_eq!(table.rows, vec![vec!["True", "", "1E+15", "1E-05", "x,y"]]);
        assert_eq!(table.to_text(CopyFormat::Fsv), "b;c;h;i;d\nTrue;;1E+15;1E-05;x,y\n");
    }

    #[test]
    fn big_integers_keep_all_digits() {
        let table = convert_from_json(r#"[{"f":12345678901234567890123}]"#).unwrap();
        assert_eq!(table.rows, vec![vec!["12345678901234567890123"]]);
    }

    #[test]
    fn json_deeper_than_newtonsoft_max_depth_is_rejected() {
        let nested = |depth: usize| format!("[{}1{}]", "{\"a\":".repeat(depth), "}".repeat(depth));
        assert_eq!(
            convert_from_json(&nested(63)).unwrap().headings,
            vec!["a_".repeat(62) + "a"]
        );
        assert_eq!(convert_from_json(&nested(64)), Err(ConvertError::NotJsonArray));
        assert_eq!(convert_from_json(&nested(5000)), Err(ConvertError::NotJsonArray));
    }
}
