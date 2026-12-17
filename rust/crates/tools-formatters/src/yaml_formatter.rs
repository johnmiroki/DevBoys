use std::collections::HashMap;
use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use pretty_yaml::config::{FormatOptions, LanguageOptions, LayoutOptions};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yaml_rust2::parser::{Event, Parser};
use yaml_rust2::scanner::{Marker, TScalarStyle};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "YamlFormatter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{f7ae}'),
        strings: "YamlFormatter",
        accepted_data_types: &[data_types::YAML],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| Ok(format_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
#[value(rename_all = "PascalCase")]
pub enum YamlIndentation {
    /// Two spaces per level.
    #[default]
    TwoSpaces,
    /// Four spaces per level.
    FourSpaces,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub indentation: YamlIndentation,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YamlError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// `output` is the re-indented YAML when the input is valid, and empty otherwise; `errors` lists what makes it
/// invalid, with one-based lines and columns.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
    pub valid: bool,
    pub errors: Vec<YamlError>,
}

pub fn format_request(request: &FormatRequest) -> FormatResponse {
    if request.input.trim().is_empty() {
        return FormatResponse {
            output: String::new(),
            valid: true,
            errors: Vec::new(),
        };
    }
    let errors = validate(&request.input);
    if !errors.is_empty() {
        return FormatResponse {
            output: String::new(),
            valid: false,
            errors,
        };
    }
    match format(&request.input, request.indentation) {
        Ok(output) => FormatResponse {
            output,
            valid: true,
            errors: Vec::new(),
        },
        Err(error) => FormatResponse {
            output: String::new(),
            valid: false,
            errors: vec![error],
        },
    }
}

/// Re-indents with pretty_yaml, which keeps comments. The input is expected to have passed `validate`.
pub fn format(input: &str, indentation: YamlIndentation) -> Result<String, YamlError> {
    let options = FormatOptions {
        layout: LayoutOptions {
            indent_width: match indentation {
                YamlIndentation::TwoSpaces => 2,
                YamlIndentation::FourSpaces => 4,
            },
            ..LayoutOptions::default()
        },
        language: LanguageOptions {
            trailing_comma: false,
            ..LanguageOptions::default()
        },
    };
    pretty_yaml::format_text(input, &options)
        .map(|text| text.trim_end_matches('\n').to_owned())
        .map_err(|error| {
            let (line, column) = crate::javascript_formatter::line_column(input, error.offset());
            YamlError {
                line,
                column,
                message: error.message().to_owned(),
            }
        })
}

/// Parses every document of the stream with yaml-rust2, a YAML 1.2 parser, and reports the first syntax error
/// and every key repeated in a mapping.
pub fn validate(input: &str) -> Vec<YamlError> {
    let mut parser = Parser::new_from_str(input);
    let mut errors = Vec::new();
    let mut stack: Vec<Container> = Vec::new();
    let mut complex_key: Option<ComplexKey> = None;
    loop {
        let (event, marker) = match parser.next_token() {
            Ok(next) => next,
            Err(error) => {
                errors.push(YamlError {
                    line: error.marker().line(),
                    column: error.marker().col() + 1,
                    message: error.info().to_owned(),
                });
                break;
            }
        };
        if event == Event::StreamEnd {
            break;
        }
        if let Some(key) = &mut complex_key {
            key.text.push_str(&describe(&event));
            key.depth += match event {
                Event::MappingStart(..) | Event::SequenceStart(..) => 1,
                Event::MappingEnd | Event::SequenceEnd => -1,
                _ => 0,
            };
            if key.depth == 0 {
                let key = complex_key.take().expect("a complex key is being read");
                add_key(&mut stack, key.text, key.text_for_message, key.marker, &mut errors);
            }
            continue;
        }
        let at_key = matches!(
            stack.last(),
            Some(Container::Mapping {
                expecting_key: true,
                ..
            })
        );
        match &event {
            Event::MappingStart(..) | Event::SequenceStart(..) if at_key => {
                complex_key = Some(ComplexKey {
                    text: describe(&event),
                    text_for_message: if matches!(event, Event::MappingStart(..)) {
                        "{...}"
                    } else {
                        "[...]"
                    }
                    .into(),
                    marker,
                    depth: 1,
                });
            }
            Event::Scalar(value, style, _, _) if at_key => {
                add_key(
                    &mut stack,
                    key_identity(value, *style),
                    value.clone(),
                    marker,
                    &mut errors,
                );
            }
            Event::Alias(id) if at_key => {
                add_key(&mut stack, format!("*{id}"), format!("*{id}"), marker, &mut errors);
            }
            Event::MappingStart(..) => {
                value_done(&mut stack);
                stack.push(Container::Mapping {
                    keys: HashMap::new(),
                    expecting_key: true,
                });
            }
            Event::SequenceStart(..) => {
                value_done(&mut stack);
                stack.push(Container::Sequence);
            }
            Event::MappingEnd | Event::SequenceEnd => {
                stack.pop();
            }
            Event::Scalar(..) | Event::Alias(_) => value_done(&mut stack),
            _ => {}
        }
    }
    errors
}

enum Container {
    Mapping {
        keys: HashMap<String, Marker>,
        expecting_key: bool,
    },
    Sequence,
}

struct ComplexKey {
    text: String,
    text_for_message: String,
    marker: Marker,
    depth: i32,
}

fn value_done(stack: &mut [Container]) {
    if let Some(Container::Mapping { expecting_key, .. }) = stack.last_mut() {
        *expecting_key = true;
    }
}

fn add_key(stack: &mut [Container], identity: String, shown: String, marker: Marker, errors: &mut Vec<YamlError>) {
    let Some(Container::Mapping { keys, expecting_key }) = stack.last_mut() else {
        return;
    };
    *expecting_key = false;
    match keys.get(&identity) {
        Some(first) => errors.push(YamlError {
            line: marker.line(),
            column: marker.col() + 1,
            message: format!(
                "Duplicate key '{shown}' (first defined at line {}, column {})",
                first.line(),
                first.col() + 1
            ),
        }),
        None => {
            keys.insert(identity, marker);
        }
    }
}

/// Plain scalars that resolve to null, booleans or numbers under the YAML 1.2 core schema compare by value;
/// everything else compares as a string, so `a` and `"a"` are the same key while `1` and `"1"` are not.
fn key_identity(value: &str, style: TScalarStyle) -> String {
    if style != TScalarStyle::Plain {
        return format!("str:{value}");
    }
    match value {
        "" | "~" | "null" | "Null" | "NULL" => "null".into(),
        "true" | "True" | "TRUE" => "bool:true".into(),
        "false" | "False" | "FALSE" => "bool:false".into(),
        _ => match value.parse::<f64>() {
            Ok(number) if value.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) => format!("num:{number}"),
            _ => format!("str:{value}"),
        },
    }
}

fn describe(event: &Event) -> String {
    match event {
        Event::Scalar(value, style, _, _) => format!("{}|", key_identity(value, *style)),
        Event::Alias(id) => format!("*{id}|"),
        Event::MappingStart(..) => "{".into(),
        Event::MappingEnd => "}".into(),
        Event::SequenceStart(..) => "[".into(),
        Event::SequenceEnd => "]".into(),
        _ => String::new(),
    }
}

/// Re-indent YAML, keeping its comments. The YAML is validated first; errors are printed to stderr.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The YAML, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Spaces per indentation level.
    #[arg(long, value_enum, ignore_case = true, default_value_t)]
    indentation: YamlIndentation,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let response = format_request(&FormatRequest {
        input,
        indentation: args.indentation,
    });
    if !response.valid {
        for error in &response.errors {
            eprintln!("line {}, column {}: {}", error.line, error.column, error.message);
        }
        return Ok(-1);
    }
    if response.output.is_empty() {
        return Ok(-1);
    }
    cli::write_output_text(&response.output, args.output_file.as_deref())?;
    Ok(0)
}

/// Validate YAML: prints compact JSON {"valid":bool,"errors":[{"line","column","message"}]}, reporting syntax
/// errors and duplicate keys with one-based line and column.
#[derive(Debug, clap::Args)]
pub struct ValidateArgs {
    /// The YAML, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
}

#[derive(Debug, Serialize)]
struct ValidationResult {
    valid: bool,
    errors: Vec<YamlError>,
}

pub fn run_validate(args: ValidateArgs) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let errors = validate(&input);
    let valid = errors.is_empty();
    println!("{}", serde_json::to_string(&ValidationResult { valid, errors })?);
    Ok(if valid { 0 } else { -1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(line: usize, column: usize, message: &str) -> YamlError {
        YamlError {
            line,
            column,
            message: message.into(),
        }
    }

    #[test]
    fn reindents_like_prettier_and_keeps_comments() {
        // Expected outputs: prettier 3.10.3 with its defaults and with --tab-width 4.
        let input = include_str!("../testdata/yaml_formatter/config.yaml");
        assert_eq!(
            format(input, YamlIndentation::TwoSpaces).unwrap(),
            include_str!("../testdata/yaml_formatter/config.yaml.prettier").trim_end()
        );
        assert_eq!(
            format(input, YamlIndentation::FourSpaces).unwrap(),
            include_str!("../testdata/yaml_formatter/config.yaml.prettier4").trim_end()
        );
    }

    #[test]
    fn reports_duplicate_keys_where_the_yaml_package_does() {
        // The `yaml` package 2.9.1 reports DUPLICATE_KEY at line 4, column 3 and line 5, column 1; it treats
        // `1` and `"1"` as different keys.
        let errors = validate(include_str!("../testdata/yaml_formatter/duplicates.yaml"));
        assert_eq!(
            errors,
            vec![
                error(4, 3, "Duplicate key 'c' (first defined at line 3, column 3)"),
                error(5, 1, "Duplicate key 'a' (first defined at line 1, column 1)"),
            ]
        );
    }

    #[test]
    fn reports_duplicate_complex_keys_and_keys_in_later_documents() {
        let errors = validate("? [a, b]\n: 1\n? [a, b]\n: 2\n---\nx: 1\nx: 2\n");
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert_eq!((errors[0].line, errors[0].column), (3, 3));
        assert_eq!((errors[1].line, errors[1].column), (7, 1));
    }

    #[test]
    fn reports_syntax_errors_where_the_yaml_package_does() {
        // The `yaml` package 2.9.1 reports BAD_INDENT at 2:1 and UNEXPECTED_TOKEN at 2:1 for these inputs.
        assert_eq!(
            validate("key: [1, 2\n"),
            vec![error(2, 1, "while parsing a flow sequence, expected ',' or ']'")]
        );
        assert_eq!(
            validate("- a\nb: 1\n"),
            vec![error(
                2,
                1,
                "while parsing a block collection, did not find expected '-' indicator"
            )]
        );
    }

    #[test]
    fn invalid_input_gives_errors_and_no_output() {
        let response = format_request(&FormatRequest {
            input: "a: 1\na: 2".into(),
            indentation: YamlIndentation::TwoSpaces,
        });
        assert!(!response.valid);
        assert_eq!(response.output, "");
        assert_eq!(response.errors.len(), 1);
    }

    #[test]
    fn invoke_takes_camel_case_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "a:   1", "indentation": "fourSpaces"}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "a: 1", "valid": true, "errors": []})
        );
    }
}
