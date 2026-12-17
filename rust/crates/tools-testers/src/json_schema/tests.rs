use serde_json::json;

use super::*;

fn assert_valid_schema_for(sample: &Value) -> Value {
    let schema = infer(sample);
    jsonschema::meta::validate(&schema).unwrap_or_else(|e| panic!("{schema} breaks the meta-schema: {e}"));
    assert_eq!(validate(&schema, sample).unwrap(), [], "{schema}");
    schema
}

#[test]
fn infers_types_properties_and_required() {
    let schema = assert_valid_schema_for(
        &json!({"name": "Ann", "age": 31, "score": 9.5, "tags": ["a"], "boss": null, "ok": true}),
    );
    assert_eq!(
        schema,
        json!({
            "$schema": DRAFT_2020_12,
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "age": {"type": "integer"},
                "score": {"type": "number"},
                "tags": {"type": "array", "items": {"type": "string"}},
                "boss": {"type": "null"},
                "ok": {"type": "boolean"}
            },
            "required": ["name", "age", "score", "tags", "boss", "ok"]
        })
    );
}

#[test]
fn array_items_merge_and_required_is_the_intersection() {
    let schema = assert_valid_schema_for(&json!([
        {"id": 1, "name": "a", "price": 1},
        {"id": 2, "price": 2.5, "note": null},
        {"id": 3, "price": 3, "note": "x"}
    ]));
    assert_eq!(
        schema["items"],
        json!({
            "type": "object",
            "properties": {
                "id": {"type": "integer"},
                "name": {"type": "string"},
                "price": {"type": "number"},
                "note": {"type": ["null", "string"]}
            },
            "required": ["id", "price"]
        })
    );
}

#[test]
fn infers_mixed_and_empty_containers() {
    let schema = assert_valid_schema_for(&json!([1, "a", [], {}, null, [true]]));
    assert_eq!(
        schema["items"],
        json!({"type": ["integer", "string", "array", "object", "null"], "items": {"type": "boolean"}, "properties": {}})
    );
    assert_eq!(
        assert_valid_schema_for(&json!([])),
        json!({"$schema": DRAFT_2020_12, "type": "array"})
    );
    assert_eq!(
        assert_valid_schema_for(&json!({})),
        json!({"$schema": DRAFT_2020_12, "type": "object", "properties": {}})
    );
    let schema = assert_valid_schema_for(&json!([{"a": 1}, 5]));
    assert!(validate(&schema, &json!([{"a": 1}, 5, "x"])).unwrap()[0].instance_path == "/2");
}

/// Expected instance paths and failing keywords are those of Python `jsonschema` 4.25's `Draft202012Validator`,
/// except that `"items": false` is reported at the extra element (`/1`) where Python reports the array (``).
#[test]
fn validation_errors_match_python_jsonschema() {
    let person = json!({"type": "object", "properties": {"name": {"type": "string"}, "age": {"type": "integer", "minimum": 0}}, "required": ["name", "age"]});
    let cases = [
        (
            person.clone(),
            json!({"name": "Ann", "age": -1}),
            vec![("/age", "minimum")],
        ),
        (person, json!({"age": "x"}), vec![("", "required"), ("/age", "type")]),
        (
            json!({"type": "array", "items": {"type": "number"}, "maxItems": 2}),
            json!([1, "a", 3]),
            vec![("", "maxItems"), ("/1", "type")],
        ),
        (
            json!({"type": "object", "additionalProperties": false, "properties": {"a/b": {"const": 1}, "m~n": {"type": "string"}}}),
            json!({"a/b": 2, "m~n": 3, "extra": true}),
            vec![("", "additionalProperties"), ("/a~1b", "const"), ("/m~0n", "type")],
        ),
        (
            json!({"$defs": {"pos": {"type": "integer", "exclusiveMinimum": 0}}, "type": "array", "prefixItems": [{"$ref": "#/$defs/pos"}], "items": false}),
            json!([0, 1]),
            vec![("/0", "exclusiveMinimum"), ("/1", "items")],
        ),
        (
            json!({"type": "string", "format": "email", "pattern": "^[a-z]+$"}),
            json!("Not-An-Email"),
            vec![("", "pattern")],
        ),
        (
            json!({"anyOf": [{"type": "string"}, {"type": "null"}]}),
            json!(1),
            vec![("", "anyOf")],
        ),
        (json!({"type": "integer"}), serde_json::from_str("1.0").unwrap(), vec![]),
    ];
    for (schema, instance, expected) in cases {
        let errors = validate(&schema, &instance).unwrap();
        let found: Vec<(&str, &str)> = errors
            .iter()
            .map(|e| (e.instance_path.as_str(), e.keyword.as_str()))
            .collect();
        assert_eq!(found, expected, "{schema} {instance}");
    }
}

#[test]
fn rejects_invalid_schemas_and_remote_references() {
    assert!(validate(&json!({"type": "strange"}), &json!(1)).is_err());
    assert!(validate(&json!({"minimum": "zero"}), &json!(1)).is_err());
    assert!(validate(&json!({"$ref": "https://example.com/schema.json"}), &json!(1)).is_err());
    assert!(validate(&json!({"$ref": "file:///etc/passwd"}), &json!(1)).is_err());
}

#[test]
fn invoke_reports_parse_errors_and_results() {
    let response = invoke("validate", json!({"schema": "{", "json": "1"})).unwrap();
    assert!(response["schemaError"].is_string());
    assert_eq!(response["valid"], false);
    let response = invoke("validate", json!({"schema": "{\"type\": \"string\"}", "json": "1"})).unwrap();
    assert_eq!(response["valid"], false);
    assert_eq!(response["errors"][0]["keyword"], "type");
    assert_eq!(response["errors"][0]["message"], "1 is not of type \"string\"");
    let response = invoke("infer", json!({"json": "[1]"})).unwrap();
    assert_eq!(
        response,
        json!({"schema": "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"type\": \"array\",\n  \"items\": {\n    \"type\": \"integer\"\n  }\n}"})
    );
}
