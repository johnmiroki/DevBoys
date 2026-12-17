use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonSchema",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E1D7}'),
        strings: "JsonSchema",
        accepted_data_types: &[data_types::JSON],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "infer" => call(payload, |r: InferRequest| Ok(infer_request(&r))),
        "validate" => call(payload, |r: ValidateRequest| Ok(validate_request(&r))),
        _ => unknown_operation(op),
    }
}

pub const DRAFT_2020_12: &str = "https://json-schema.org/draft/2020-12/schema";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InferRequest {
    pub json: String,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InferResponse {
    /// The inferred schema, indented with two spaces.
    pub schema: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateRequest {
    pub schema: String,
    pub json: String,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ValidateResponse {
    pub valid: bool,
    pub errors: Vec<SchemaError>,
    /// The schema is not JSON, or not a valid schema of its draft.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json_error: Option<String>,
}

/// One failed assertion: `instancePath` points into the JSON (RFC 6901), `schemaPath` into the schema.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SchemaError {
    pub instance_path: String,
    pub schema_path: String,
    pub keyword: String,
    pub message: String,
}

fn infer_request(request: &InferRequest) -> InferResponse {
    match serde_json::from_str::<Value>(&request.json) {
        Ok(value) => InferResponse {
            schema: serde_json::to_string_pretty(&infer(&value)).expect("a JSON value always serializes"),
            error: None,
        },
        Err(e) => InferResponse {
            error: Some(e.to_string()),
            ..InferResponse::default()
        },
    }
}

/// What the samples seen at one place of the document have in common.
#[derive(Debug, Default)]
struct Shape {
    types: Vec<&'static str>,
    properties: Vec<(String, Shape)>,
    /// Keys present in every object sample; `None` until an object is seen.
    required: Option<Vec<String>>,
    items: Option<Box<Shape>>,
}

impl Shape {
    fn add_type(&mut self, name: &'static str) {
        match name {
            "integer" if self.types.contains(&"number") => {}
            "number" if self.types.contains(&"integer") => {
                self.types.retain(|t| *t != "integer");
                self.types.push("number");
            }
            _ if !self.types.contains(&name) => self.types.push(name),
            _ => {}
        }
    }

    fn add(&mut self, value: &Value) {
        match value {
            Value::Null => self.add_type("null"),
            Value::Bool(_) => self.add_type("boolean"),
            Value::Number(n) if n.is_i64() || n.is_u64() => self.add_type("integer"),
            Value::Number(_) => self.add_type("number"),
            Value::String(_) => self.add_type("string"),
            Value::Array(elements) => {
                self.add_type("array");
                for element in elements {
                    self.items.get_or_insert_default().add(element);
                }
            }
            Value::Object(object) => {
                self.add_type("object");
                for (key, value) in object {
                    match self.properties.iter_mut().find(|(name, _)| name == key) {
                        Some((_, shape)) => shape.add(value),
                        None => {
                            let mut shape = Shape::default();
                            shape.add(value);
                            self.properties.push((key.clone(), shape));
                        }
                    }
                }
                let keys = object.keys().cloned();
                self.required = Some(match self.required.take() {
                    None => keys.collect(),
                    Some(required) => required.into_iter().filter(|key| object.contains_key(key)).collect(),
                });
            }
        }
    }

    fn to_schema(&self) -> Map<String, Value> {
        let mut schema = Map::new();
        match self.types.as_slice() {
            [] => {}
            [single] => {
                schema.insert("type".into(), json!(single));
            }
            many => {
                schema.insert("type".into(), json!(many));
            }
        }
        if self.types.contains(&"object") {
            let properties: Map<String, Value> = self
                .properties
                .iter()
                .map(|(name, shape)| (name.clone(), Value::Object(shape.to_schema())))
                .collect();
            schema.insert("properties".into(), Value::Object(properties));
            if let Some(required) = self.required.as_ref().filter(|r| !r.is_empty()) {
                schema.insert("required".into(), json!(required));
            }
        }
        if let Some(items) = &self.items {
            schema.insert("items".into(), Value::Object(items.to_schema()));
        }
        schema
    }
}

/// Infers a draft 2020-12 schema that the sample satisfies: the types seen at each place, the properties of
/// objects with the keys present in every sample as `required`, and one `items` schema covering all elements of
/// an array. Integers and other numbers seen at one place merge into `number`.
pub fn infer(sample: &Value) -> Value {
    let mut shape = Shape::default();
    shape.add(sample);
    let mut schema = Map::new();
    schema.insert("$schema".into(), json!(DRAFT_2020_12));
    schema.extend(shape.to_schema());
    Value::Object(schema)
}

fn validate_request(request: &ValidateRequest) -> ValidateResponse {
    let schema = serde_json::from_str::<Value>(&request.schema);
    let instance = serde_json::from_str::<Value>(&request.json);
    let (schema, instance) = match (schema, instance) {
        (Ok(schema), Ok(instance)) => (schema, instance),
        (schema, instance) => {
            return ValidateResponse {
                schema_error: schema.err().map(|e| e.to_string()),
                json_error: instance.err().map(|e| e.to_string()),
                ..ValidateResponse::default()
            };
        }
    };
    match validate(&schema, &instance) {
        Ok(errors) => ValidateResponse {
            valid: errors.is_empty(),
            errors,
            ..ValidateResponse::default()
        },
        Err(schema_error) => ValidateResponse {
            schema_error: Some(schema_error),
            ..ValidateResponse::default()
        },
    }
}

/// Validates with the draft named by `$schema` (2020-12 when absent). Formats are annotations only, as the
/// specification's default. A `$ref` to anything outside the schema cannot be resolved: there is no network or
/// file access.
pub fn validate(schema: &Value, instance: &Value) -> Result<Vec<SchemaError>, String> {
    let validator = jsonschema::validator_for(schema).map_err(|e| e.to_string())?;
    let mut errors: Vec<SchemaError> = validator
        .iter_errors(instance)
        .map(|error| {
            let schema_path = error.schema_path().as_str().to_owned();
            SchemaError {
                instance_path: error.instance_path().as_str().to_owned(),
                keyword: schema_path.rsplit('/').next().unwrap_or_default().to_owned(),
                schema_path,
                message: error.to_string(),
            }
        })
        .collect();
    errors.sort_by(|a, b| (&a.instance_path, &a.schema_path).cmp(&(&b.instance_path, &b.schema_path)));
    Ok(errors)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Action {
    /// Infer a draft 2020-12 schema from the sample JSON.
    #[value(name = "infer")]
    Infer,
    /// Validate the JSON against the schema.
    #[value(name = "validate")]
    Validate,
}

/// Infer a JSON Schema (draft 2020-12) from sample JSON, or validate JSON against a schema.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// What to do.
    #[arg(short, long, value_enum, required = true)]
    action: Action,
    /// The JSON (sample to infer from, or document to validate), or a path to a file holding it ('-' reads stdin).
    #[arg(short, long, required = true)]
    json: String,
    /// The schema to validate against, or a path to a file holding it. Required by 'validate'.
    #[arg(short, long, required_if_eq("action", "validate"))]
    schema: Option<String>,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

/// `infer` prints the schema. `validate` prints `{"valid":…,"errors":[…]}`; exits with -1 only when the JSON or the
/// schema cannot be read.
pub fn run(args: Args) -> anyhow::Result<i32> {
    let json = cli::read_input_text(&args.json)?;
    match args.action {
        Action::Infer => {
            let response = infer_request(&InferRequest { json });
            if let Some(error) = response.error {
                eprintln!("{error}");
                return Ok(-1);
            }
            cli::write_output_text(&response.schema, args.output_file.as_deref())?;
            Ok(0)
        }
        Action::Validate => {
            let schema = cli::read_input_text(args.schema.as_deref().unwrap_or_default())?;
            let response = validate_request(&ValidateRequest { schema, json });
            if let Some(error) = response.schema_error.as_ref().or(response.json_error.as_ref()) {
                eprintln!("{error}");
                return Ok(-1);
            }
            let output = json!({"valid": response.valid, "errors": response.errors});
            cli::write_output_text(&output.to_string(), args.output_file.as_deref())?;
            Ok(0)
        }
    }
}

#[cfg(test)]
mod tests;
