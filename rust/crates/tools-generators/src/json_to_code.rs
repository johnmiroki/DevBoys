use std::collections::HashSet;
use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonToCodeTypes",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E1D7}'),
        strings: "JsonToCodeTypes",
        accepted_data_types: &[data_types::JSON],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "generate" => call(payload, |r: GenerateRequest| Ok(generate(&r))),
        _ => unknown_operation(op),
    }
}

const DEFAULT_ROOT_NAME: &str = "Root";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// TypeScript interfaces.
    #[default]
    #[value(name = "typescript", alias = "ts")]
    TypeScript,
    /// C# classes for System.Text.Json.
    #[value(name = "csharp", alias = "cs")]
    CSharp,
    /// Java classes for Jackson.
    #[value(name = "java")]
    Java,
    /// Go structs with json tags.
    #[value(name = "go")]
    Go,
    /// Rust structs deriving serde Serialize and Deserialize.
    #[value(name = "rust", alias = "rs")]
    Rust,
    /// Python dataclasses.
    #[value(name = "python", alias = "py")]
    Python,
    /// Kotlin data classes for kotlinx.serialization.
    #[value(name = "kotlin", alias = "kt")]
    Kotlin,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    #[serde(default)]
    pub json: String,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub root_type_name: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    pub output: String,
    /// `InvalidJson` when the input does not parse.
    pub error: Option<&'static str>,
}

pub fn generate(request: &GenerateRequest) -> GenerateResponse {
    if request.json.trim().is_empty() {
        return GenerateResponse {
            output: String::new(),
            error: None,
        };
    }
    match generate_code(&request.json, request.language, &request.root_type_name) {
        Ok(output) => GenerateResponse { output, error: None },
        Err(error) => GenerateResponse {
            output: String::new(),
            error: Some(error),
        },
    }
}

pub fn generate_code(json: &str, language: Language, root_type_name: &str) -> Result<String, &'static str> {
    let value: Value = serde_json::from_str(json).map_err(|_| "InvalidJson")?;
    let model = Model::build(&infer(&value), root_type_name);
    let code = match language {
        Language::TypeScript => typescript(&model),
        Language::CSharp => csharp(&model),
        Language::Java => java(&model),
        Language::Go => go(&model),
        Language::Rust => rust(&model),
        Language::Python => python(&model),
        Language::Kotlin => kotlin(&model),
    };
    Ok(code.trim_start().to_owned())
}

#[derive(Debug, Clone, PartialEq)]
struct Shape {
    nullable: bool,
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Unknown,
    Bool,
    Int,
    Float,
    String,
    Array(Box<Shape>),
    Object(Vec<FieldShape>),
    Any,
}

#[derive(Debug, Clone, PartialEq)]
struct FieldShape {
    key: String,
    shape: Shape,
    optional: bool,
}

impl Shape {
    fn of(kind: Kind) -> Self {
        Shape { nullable: false, kind }
    }
}

fn infer(value: &Value) -> Shape {
    match value {
        Value::Null => Shape {
            nullable: true,
            kind: Kind::Unknown,
        },
        Value::Bool(_) => Shape::of(Kind::Bool),
        Value::Number(number) if number.is_f64() => Shape::of(Kind::Float),
        Value::Number(_) => Shape::of(Kind::Int),
        Value::String(_) => Shape::of(Kind::String),
        Value::Array(items) => {
            let item = items
                .iter()
                .map(infer)
                .reduce(merge)
                .unwrap_or(Shape::of(Kind::Unknown));
            Shape::of(Kind::Array(Box::new(item)))
        }
        Value::Object(map) => Shape::of(Kind::Object(
            map.iter()
                .map(|(key, value)| FieldShape {
                    key: key.clone(),
                    shape: infer(value),
                    optional: false,
                })
                .collect(),
        )),
    }
}

fn merge(a: Shape, b: Shape) -> Shape {
    Shape {
        nullable: a.nullable || b.nullable,
        kind: merge_kinds(a.kind, b.kind),
    }
}

fn merge_kinds(a: Kind, b: Kind) -> Kind {
    match (a, b) {
        (Kind::Unknown, kind) | (kind, Kind::Unknown) => kind,
        (Kind::Int, Kind::Float) | (Kind::Float, Kind::Int) => Kind::Float,
        (Kind::Array(a), Kind::Array(b)) => Kind::Array(Box::new(merge(*a, *b))),
        (Kind::Object(a), Kind::Object(b)) => Kind::Object(merge_fields(a, b)),
        (a, b) if a == b => a,
        _ => Kind::Any,
    }
}

fn merge_fields(mut fields: Vec<FieldShape>, other: Vec<FieldShape>) -> Vec<FieldShape> {
    let mut present = vec![false; fields.len()];
    for field in other {
        match fields.iter().position(|existing| existing.key == field.key) {
            Some(index) => {
                let existing = &mut fields[index];
                let shape = std::mem::replace(&mut existing.shape, Shape::of(Kind::Unknown));
                existing.shape = merge(shape, field.shape);
                existing.optional |= field.optional;
                present[index] = true;
            }
            None => {
                fields.push(FieldShape {
                    optional: true,
                    ..field
                });
                present.push(true);
            }
        }
    }
    for (field, present) in fields.iter_mut().zip(present) {
        field.optional |= !present;
    }
    fields
}

#[derive(Debug, Clone, PartialEq)]
struct Type {
    nullable: bool,
    base: Base,
}

#[derive(Debug, Clone, PartialEq)]
enum Base {
    Any,
    Bool,
    Int,
    Float,
    String,
    Array(Box<Type>),
    Class(usize),
}

#[derive(Debug)]
struct Class {
    name: String,
    hint: String,
    shape: Vec<FieldShape>,
    fields: Vec<Field>,
}

#[derive(Debug)]
struct Field {
    key: String,
    ty: Type,
    optional: bool,
}

#[derive(Debug)]
struct Model {
    root_name: String,
    root: Type,
    classes: Vec<Class>,
}

const RESERVED_TYPE_NAMES: &[&str] = &[
    "Any",
    "Array",
    "Boolean",
    "Box",
    "Class",
    "Date",
    "Dict",
    "Double",
    "Error",
    "Integer",
    "JsonElement",
    "JsonIgnore",
    "JsonIgnoreCondition",
    "JsonInclude",
    "JsonProperty",
    "JsonPropertyName",
    "List",
    "Long",
    "Map",
    "Number",
    "Object",
    "Option",
    "Optional",
    "Record",
    "Result",
    "Self",
    "SerialName",
    "Serializable",
    "String",
    "Type",
    "Vec",
];

impl Model {
    fn build(shape: &Shape, root_type_name: &str) -> Model {
        let root_name = type_name(if root_type_name.trim().is_empty() {
            DEFAULT_ROOT_NAME
        } else {
            root_type_name
        });
        let mut model = Model {
            root_name: root_name.clone(),
            root: Type {
                nullable: false,
                base: Base::Any,
            },
            classes: Vec::new(),
        };
        model.root = match &shape.kind {
            Kind::Array(item) => {
                let item = model.resolve(item, &format!("{root_name}Element"), "", false);
                Type {
                    nullable: shape.nullable,
                    base: Base::Array(Box::new(item)),
                }
            }
            _ => model.resolve(shape, &root_name, "", false),
        };
        model
    }

    fn resolve(&mut self, shape: &Shape, hint: &str, parent: &str, singular: bool) -> Type {
        let base = match &shape.kind {
            Kind::Unknown | Kind::Any => Base::Any,
            Kind::Bool => Base::Bool,
            Kind::Int => Base::Int,
            Kind::Float => Base::Float,
            Kind::String => Base::String,
            Kind::Array(item) => Base::Array(Box::new(self.resolve(item, hint, parent, true))),
            Kind::Object(fields) => {
                let hint = type_name(&if singular { singularize(hint) } else { hint.to_owned() });
                Base::Class(self.class(fields, &hint, parent))
            }
        };
        Type {
            nullable: shape.nullable,
            base,
        }
    }

    fn class(&mut self, shape: &[FieldShape], hint: &str, parent: &str) -> usize {
        if let Some(index) = self.classes.iter().position(|c| c.hint == hint && c.shape == shape) {
            return index;
        }
        let name = self.unique_class_name(hint, parent);
        let index = self.classes.len();
        self.classes.push(Class {
            name: name.clone(),
            hint: hint.to_owned(),
            shape: shape.to_vec(),
            fields: Vec::new(),
        });
        let fields = shape
            .iter()
            .map(|field| Field {
                key: field.key.clone(),
                ty: self.resolve(&field.shape, &field.key, &name, false),
                optional: field.optional,
            })
            .collect();
        self.classes[index].fields = fields;
        index
    }

    fn unique_class_name(&self, hint: &str, parent: &str) -> String {
        let taken = |name: &str| name == self.root_name || self.classes.iter().any(|c| c.name == name);
        let is_root_class = self.classes.is_empty() && hint == self.root_name;
        if is_root_class || !taken(hint) {
            return hint.to_owned();
        }
        let prefixed = format!("{parent}{hint}");
        if !parent.is_empty() && !taken(&prefixed) {
            return prefixed;
        }
        (2..)
            .map(|n| format!("{hint}{n}"))
            .find(|name| !taken(name))
            .expect("an unused name")
    }

    fn class_name(&self, index: usize) -> &str {
        &self.classes[index].name
    }

    fn uses(&self, predicate: impl Fn(&Field) -> bool) -> bool {
        self.classes.iter().flat_map(|c| &c.fields).any(predicate)
    }

    fn uses_type(&self, predicate: impl Fn(&Base) -> bool + Copy) -> bool {
        contains(&self.root, predicate) || self.uses(|field| contains(&field.ty, predicate))
    }
}

fn contains(ty: &Type, predicate: impl Fn(&Base) -> bool + Copy) -> bool {
    predicate(&ty.base)
        || match &ty.base {
            Base::Array(item) => contains(item, predicate),
            _ => false,
        }
}

fn singularize(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    if lower.len() > 3 && lower.ends_with("ies") {
        format!("{}y", &word[..word.len() - 3])
    } else if ["ses", "xes", "ches", "shes"]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
    {
        word[..word.len() - 2].to_owned()
    } else if lower.len() > 1 && lower.ends_with('s') && !lower.ends_with("ss") {
        word[..word.len() - 1].to_owned()
    } else {
        format!("{word}Item")
    }
}

fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut words = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        if let Some(previous) = current.chars().last() {
            let next_is_lower = chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
            let boundary = c.is_ascii_uppercase()
                && (previous.is_ascii_lowercase()
                    || previous.is_ascii_digit()
                    || previous.is_ascii_uppercase() && next_is_lower);
            if boundary {
                words.push(std::mem::take(&mut current));
            }
        }
        current.push(c);
    }
    if !current.is_empty() {
        words.push(current);
    }
    if words.is_empty() {
        words.push("field".to_owned());
    }
    if words[0].starts_with(|c: char| c.is_ascii_digit()) {
        words.insert(0, "the".to_owned());
    }
    words
}

fn capitalize(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

fn pascal_case(text: &str) -> String {
    words(text).iter().map(|w| capitalize(w)).collect()
}

fn camel_case(text: &str) -> String {
    let words = words(text);
    words[0].to_ascii_lowercase() + &words[1..].iter().map(|w| capitalize(w)).collect::<String>()
}

fn snake_case(text: &str) -> String {
    words(text)
        .iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("_")
}

fn type_name(text: &str) -> String {
    let name = pascal_case(text);
    if RESERVED_TYPE_NAMES.contains(&name.as_str()) {
        format!("{name}Type")
    } else {
        name
    }
}

const GO_INITIALISMS: &[&str] = &[
    "api", "ascii", "cpu", "css", "dns", "eof", "guid", "html", "http", "https", "id", "ip", "json", "sql", "ssh",
    "tcp", "tls", "ttl", "udp", "ui", "uid", "uri", "url", "utf8", "uuid", "xml",
];

fn go_name(text: &str) -> String {
    words(text)
        .iter()
        .map(|w| {
            if GO_INITIALISMS.contains(&w.to_ascii_lowercase().as_str()) {
                w.to_ascii_uppercase()
            } else {
                capitalize(w)
            }
        })
        .collect()
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn avoid_keyword(name: String, keywords: &[&str]) -> String {
    if keywords.contains(&name.as_str()) {
        name + "_"
    } else {
        name
    }
}

fn unique(name: String, used: &mut HashSet<String>) -> String {
    let name = if used.contains(&name) {
        (2..)
            .map(|n| format!("{name}{n}"))
            .find(|n| !used.contains(n))
            .expect("an unused name")
    } else {
        name
    };
    used.insert(name.clone());
    name
}

/// Quotes text as a string literal in C-like languages; `unicode` formats the code of other control characters.
fn quote(text: &str, unicode: fn(u32) -> String, extra: &[(char, &str)]) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&unicode(c as u32)),
            c => match extra.iter().find(|(special, _)| *special == c) {
                Some((_, escaped)) => out.push_str(escaped),
                None => out.push(c),
            },
        }
    }
    out.push('"');
    out
}

fn quote_c(text: &str) -> String {
    quote(text, |code| format!("\\u{code:04x}"), &[])
}

fn quote_rust(text: &str) -> String {
    quote(text, |code| format!("\\u{{{code:x}}}"), &[])
}

fn quote_kotlin(text: &str) -> String {
    quote(text, |code| format!("\\u{code:04x}"), &[('$', "\\$")])
}

fn quote_python(text: &str) -> String {
    quote(text, |code| format!("\\x{code:02x}"), &[])
}

fn typescript(model: &Model) -> String {
    fn ty(model: &Model, t: &Type) -> String {
        let name = base(model, &t.base);
        if t.nullable && t.base != Base::Any {
            format!("{name} | null")
        } else {
            name
        }
    }
    fn base(model: &Model, base: &Base) -> String {
        match base {
            Base::Any => "any".into(),
            Base::Bool => "boolean".into(),
            Base::Int | Base::Float => "number".into(),
            Base::String => "string".into(),
            Base::Class(index) => model.class_name(*index).into(),
            Base::Array(item) if item.nullable && item.base != Base::Any => format!("({})[]", ty(model, item)),
            Base::Array(item) => format!("{}[]", ty(model, item)),
        }
    }
    let mut blocks = Vec::new();
    if !matches!(model.root.base, Base::Class(_)) {
        blocks.push(format!(
            "export type {} = {};\n",
            model.root_name,
            ty(model, &model.root)
        ));
    }
    for class in &model.classes {
        let mut block = format!("export interface {} {{\n", class.name);
        for field in &class.fields {
            let name = if is_identifier(&field.key) {
                field.key.clone()
            } else {
                quote_c(&field.key)
            };
            let optional = if field.optional { "?" } else { "" };
            block += &format!("    {name}{optional}: {};\n", ty(model, &field.ty));
        }
        block += "}\n";
        blocks.push(block);
    }
    blocks.join("\n")
}

fn csharp(model: &Model) -> String {
    if model.classes.is_empty() {
        return format!("// {}: {}\n", model.root_name, csharp_type(model, &model.root));
    }
    let mut out = String::from("#nullable enable\n\n");
    if model.uses(|f| contains(&f.ty, |b| matches!(b, Base::Array(_)))) {
        out += "using System.Collections.Generic;\n";
    }
    out += "using System.Text.Json.Serialization;\n";
    if !matches!(model.root.base, Base::Class(_)) {
        out += &format!("\n// {}: {}\n", model.root_name, csharp_type(model, &model.root));
    }
    for class in &model.classes {
        let mut used = HashSet::from([class.name.clone()]);
        let properties: Vec<String> = class
            .fields
            .iter()
            .map(|field| {
                let name = unique(pascal_case(&field.key), &mut used);
                let mut property = format!("    [JsonPropertyName({})]\n", quote_c(&field.key));
                if field.optional {
                    property += "    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]\n";
                }
                let field_ty = Type {
                    nullable: field.ty.nullable || field.optional,
                    base: field.ty.base.clone(),
                };
                property += &format!("    public {} {name} {{ get; set; }}\n", csharp_type(model, &field_ty));
                property
            })
            .collect();
        out += &format!("\npublic class {}\n{{\n{}}}\n", class.name, properties.join("\n"));
    }
    out
}

fn csharp_type(model: &Model, item: &Type) -> String {
    let name = match &item.base {
        Base::Any => "object".into(),
        Base::Bool => "bool".into(),
        Base::Int => "long".into(),
        Base::Float => "double".into(),
        Base::String => "string".into(),
        Base::Class(index) => model.class_name(*index).into(),
        Base::Array(inner) => format!("List<{}>", csharp_type(model, inner)),
    };
    if item.nullable { name + "?" } else { name }
}

const JAVA_KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "var",
    "void",
    "volatile",
    "while",
    "yield",
    "record",
    "sealed",
    "permits",
    "_",
];

fn java(model: &Model) -> String {
    fn ty(model: &Model, t: &Type, boxed: bool) -> String {
        let boxed = boxed || t.nullable;
        match &t.base {
            Base::Any => "Object".into(),
            Base::Bool if boxed => "Boolean".into(),
            Base::Bool => "boolean".into(),
            Base::Int if boxed => "Long".into(),
            Base::Int => "long".into(),
            Base::Float if boxed => "Double".into(),
            Base::Float => "double".into(),
            Base::String => "String".into(),
            Base::Class(index) => model.class_name(*index).into(),
            Base::Array(item) => format!("List<{}>", ty(model, item, true)),
        }
    }
    fn class(model: &Model, class: &Class, indent: &str, modifiers: &str, nested: &[String]) -> String {
        let mut used = HashSet::new();
        let mut body = String::new();
        for field in &class.fields {
            let name = unique(avoid_keyword(camel_case(&field.key), JAVA_KEYWORDS), &mut used);
            if name != field.key {
                body += &format!("{indent}    @JsonProperty({})\n", quote_c(&field.key));
            }
            if field.optional {
                body += &format!("{indent}    @JsonInclude(JsonInclude.Include.NON_NULL)\n");
            }
            body += &format!("{indent}    public {} {name};\n", ty(model, &field.ty, field.optional));
        }
        for nested in nested {
            body += "\n";
            body += nested;
        }
        format!("{indent}public {modifiers}class {} {{\n{body}{indent}}}\n", class.name)
    }
    let mut imports = Vec::new();
    if model.uses(|f| f.optional) {
        imports.push("import com.fasterxml.jackson.annotation.JsonInclude;\n");
    }
    let renamed = model.classes.iter().any(|class| {
        let mut used = HashSet::new();
        class
            .fields
            .iter()
            .any(|f| unique(avoid_keyword(camel_case(&f.key), JAVA_KEYWORDS), &mut used) != f.key)
    });
    if renamed {
        imports.push("import com.fasterxml.jackson.annotation.JsonProperty;\n");
    }
    if model.uses_type(|b| matches!(b, Base::Array(_))) {
        imports.push("import java.util.List;\n");
    }
    let mut out = imports.concat();
    if !matches!(model.root.base, Base::Class(_)) {
        if !out.is_empty() {
            out += "\n";
        }
        out += &format!("// {}: {}\n", model.root_name, ty(model, &model.root, false));
    }
    if let Some((top, rest)) = model.classes.split_first() {
        let nested: Vec<String> = rest.iter().map(|c| class(model, c, "    ", "static ", &[])).collect();
        if !out.is_empty() {
            out += "\n";
        }
        out += &class(model, top, "", "", &nested);
    }
    out
}

fn go(model: &Model) -> String {
    let mut blocks = Vec::new();
    if !matches!(model.root.base, Base::Class(_)) {
        blocks.push(format!(
            "type {} {}\n",
            model.root_name,
            go_type(model, &model.root, false)
        ));
    }
    for class in &model.classes {
        let mut used = HashSet::new();
        let rows: Vec<[String; 3]> = class
            .fields
            .iter()
            .map(|field| {
                let name = unique(go_name(&field.key), &mut used);
                let omit = if field.optional { ",omitempty" } else { "" };
                let tag = format!("json:{}", quote_c(&format!("{}{omit}", field.key)));
                // A raw string cannot hold a backtick; an interpreted string literal is also a valid struct tag.
                let tag = if tag.contains('`') {
                    quote_c(&tag)
                } else {
                    format!("`{tag}`")
                };
                [name, go_type(model, &field.ty, field.optional), tag]
            })
            .collect();
        let name_width = rows.iter().map(|r| r[0].len()).max().unwrap_or(0);
        let type_width = rows.iter().map(|r| r[1].len()).max().unwrap_or(0);
        let mut block = format!("type {} struct {{\n", class.name);
        for [name, ty, tag] in rows {
            block += &format!("\t{name:name_width$} {ty:type_width$} {tag}\n");
        }
        block += "}\n";
        blocks.push(block);
    }
    blocks.join("\n")
}

fn go_type(model: &Model, ty: &Type, optional: bool) -> String {
    let name = match &ty.base {
        Base::Any => return "any".into(),
        Base::Array(item) => return format!("[]{}", go_type(model, item, false)),
        Base::Bool => "bool".to_owned(),
        Base::Int => "int64".to_owned(),
        Base::Float => "float64".to_owned(),
        Base::String => "string".to_owned(),
        Base::Class(index) => model.class_name(*index).to_owned(),
    };
    if ty.nullable || optional {
        format!("*{name}")
    } else {
        name
    }
}

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn",
    "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self",
    "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become",
    "box", "do", "final", "macro", "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

fn rust(model: &Model) -> String {
    fn ty(model: &Model, t: &Type, optional: bool) -> String {
        let name = match &t.base {
            Base::Any => return "serde_json::Value".into(),
            Base::Bool => "bool".to_owned(),
            Base::Int => "i64".to_owned(),
            Base::Float => "f64".to_owned(),
            Base::String => "String".to_owned(),
            Base::Class(index) => model.class_name(*index).to_owned(),
            Base::Array(item) => format!("Vec<{}>", ty(model, item, false)),
        };
        if t.nullable || optional {
            format!("Option<{name}>")
        } else {
            name
        }
    }
    let mut blocks = Vec::new();
    if !model.classes.is_empty() {
        blocks.push("use serde::{Deserialize, Serialize};\n".to_owned());
    }
    if !matches!(model.root.base, Base::Class(_)) {
        blocks.push(format!(
            "pub type {} = {};\n",
            model.root_name,
            ty(model, &model.root, false)
        ));
    }
    for class in &model.classes {
        let mut used = HashSet::new();
        let mut block = format!(
            "#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\npub struct {} {{\n",
            class.name
        );
        for field in &class.fields {
            let name = unique(avoid_keyword(snake_case(&field.key), RUST_KEYWORDS), &mut used);
            if name != field.key {
                block += &format!("    #[serde(rename = {})]\n", quote_rust(&field.key));
            }
            if field.optional {
                let skip = if field.ty.base == Base::Any {
                    "serde_json::Value::is_null"
                } else {
                    "Option::is_none"
                };
                block += &format!("    #[serde(default, skip_serializing_if = \"{skip}\")]\n");
            }
            block += &format!("    pub {name}: {},\n", ty(model, &field.ty, field.optional));
        }
        if class.fields.is_empty() {
            block.pop();
        }
        block += "}\n";
        blocks.push(block);
    }
    blocks.join("\n")
}

const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
    "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

fn python(model: &Model) -> String {
    fn ty(model: &Model, t: &Type, optional: bool) -> String {
        let name = match &t.base {
            Base::Any => return "Any".into(),
            Base::Bool => "bool".to_owned(),
            Base::Int => "int".to_owned(),
            Base::Float => "float".to_owned(),
            Base::String => "str".to_owned(),
            Base::Class(index) => model.class_name(*index).to_owned(),
            Base::Array(item) => format!("List[{}]", ty(model, item, false)),
        };
        if t.nullable || optional {
            format!("Optional[{name}]")
        } else {
            name
        }
    }
    let mut typing = Vec::new();
    if model.uses_type(|b| *b == Base::Any) {
        typing.push("Any");
    }
    if model.uses_type(|b| matches!(b, Base::Array(_))) {
        typing.push("List");
    }
    let nullable = |t: &Type| t.nullable && t.base != Base::Any;
    if model.uses(|f| f.optional && f.ty.base != Base::Any || contains_nullable(&f.ty, nullable))
        || contains_nullable(&model.root, nullable)
    {
        typing.push("Optional");
    }
    let mut out = String::new();
    if !model.classes.is_empty() {
        out += "from __future__ import annotations\n\nimport dataclasses\n";
    }
    if !typing.is_empty() {
        out += &format!("from typing import {}\n", typing.join(", "));
    }
    for class in &model.classes {
        let mut used = HashSet::new();
        let mut required = Vec::new();
        let mut optional = Vec::new();
        for field in &class.fields {
            let preferred = if is_identifier(&field.key) && !PYTHON_KEYWORDS.contains(&field.key.as_str()) {
                field.key.clone()
            } else {
                avoid_keyword(snake_case(&field.key), PYTHON_KEYWORDS)
            };
            let name = unique(preferred, &mut used);
            let metadata = (name != field.key).then(|| format!("metadata={{\"json\": {}}}", quote_python(&field.key)));
            let default = match (field.optional, metadata) {
                (false, None) => String::new(),
                (false, Some(metadata)) => format!(" = dataclasses.field({metadata})"),
                (true, None) => " = None".to_owned(),
                (true, Some(metadata)) => format!(" = dataclasses.field(default=None, {metadata})"),
            };
            let line = format!("    {name}: {}{default}\n", ty(model, &field.ty, field.optional));
            if field.optional {
                optional.push(line);
            } else {
                required.push(line);
            }
        }
        let body = if class.fields.is_empty() {
            "    pass\n".to_owned()
        } else {
            required.concat() + &optional.concat()
        };
        out += &format!("\n\n@dataclasses.dataclass\nclass {}:\n{body}", class.name);
    }
    if !matches!(model.root.base, Base::Class(_)) {
        out += &format!("\n\n{} = {}\n", model.root_name, ty(model, &model.root, false));
    }
    out
}

fn contains_nullable(ty: &Type, predicate: impl Fn(&Type) -> bool + Copy) -> bool {
    predicate(ty)
        || match &ty.base {
            Base::Array(item) => contains_nullable(item, predicate),
            _ => false,
        }
}

const KOTLIN_KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

fn kotlin(model: &Model) -> String {
    fn ty(model: &Model, t: &Type, optional: bool) -> String {
        let name = match &t.base {
            Base::Any => "JsonElement".to_owned(),
            Base::Bool => "Boolean".to_owned(),
            Base::Int => "Long".to_owned(),
            Base::Float => "Double".to_owned(),
            Base::String => "String".to_owned(),
            Base::Class(index) => model.class_name(*index).to_owned(),
            Base::Array(item) => format!("List<{}>", ty(model, item, false)),
        };
        if t.nullable || optional {
            format!("{name}?")
        } else {
            name
        }
    }
    let mut out = String::new();
    let renamed = model.classes.iter().any(|class| {
        let mut used = HashSet::new();
        class
            .fields
            .iter()
            .any(|f| unique(avoid_keyword(camel_case(&f.key), KOTLIN_KEYWORDS), &mut used) != f.key)
    });
    if renamed {
        out += "import kotlinx.serialization.SerialName\n";
    }
    if !model.classes.is_empty() {
        out += "import kotlinx.serialization.Serializable\n";
    }
    if model.uses_type(|b| *b == Base::Any) {
        out += "import kotlinx.serialization.json.JsonElement\n";
    }
    if !matches!(model.root.base, Base::Class(_)) {
        out += &format!("\ntypealias {} = {}\n", model.root_name, ty(model, &model.root, false));
    }
    for class in &model.classes {
        if class.fields.is_empty() {
            out += &format!("\n@Serializable\nclass {}\n", class.name);
            continue;
        }
        let mut used = HashSet::new();
        let parameters: Vec<String> = class
            .fields
            .iter()
            .map(|field| {
                let name = unique(avoid_keyword(camel_case(&field.key), KOTLIN_KEYWORDS), &mut used);
                let mut parameter = String::new();
                if name != field.key {
                    parameter += &format!("    @SerialName({})\n", quote_kotlin(&field.key));
                }
                let default = if field.optional { " = null" } else { "" };
                parameter += &format!("    val {name}: {}{default}", ty(model, &field.ty, field.optional));
                parameter
            })
            .collect();
        out += &format!(
            "\n@Serializable\ndata class {}(\n{}\n)\n",
            class.name,
            parameters.join(",\n")
        );
    }
    out
}

/// Generate TypeScript, C#, Java, Go, Rust, Python or Kotlin types from a sample JSON document.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Sample JSON text, or a path to a JSON file ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// The language of the generated types.
    #[arg(short, long, value_enum, ignore_case = true, default_value = "typescript")]
    language: Language,
    /// The name of the type generated for the JSON root.
    #[arg(short, long, default_value = DEFAULT_ROOT_NAME)]
    root: String,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    match generate_code(&input, args.language, &args.root) {
        Ok(output) => {
            cli::write_output_text(output.trim_end(), args.output_file.as_deref())?;
            Ok(0)
        }
        Err(_) => {
            eprintln!("Invalid JSON");
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use std::process::Command;

    const SAMPLE: &str = r#"{"id": 1, "first-name": "Ann", "class": true, "tags": ["a"], "address": {"zip": null}, "orders": [{"id": 1, "total": 10}, {"id": 2, "total": 12.5, "note": "gift"}, {"id": 3, "total": 7, "note": null}]}"#;

    const TYPESCRIPT: &str = r###"export interface Root {
    id: number;
    "first-name": string;
    class: boolean;
    tags: string[];
    address: Address;
    orders: Order[];
}

export interface Address {
    zip: any;
}

export interface Order {
    id: number;
    total: number;
    note?: string | null;
}
"###;

    const CSHARP: &str = r###"#nullable enable

using System.Collections.Generic;
using System.Text.Json.Serialization;

public class Root
{
    [JsonPropertyName("id")]
    public long Id { get; set; }

    [JsonPropertyName("first-name")]
    public string FirstName { get; set; }

    [JsonPropertyName("class")]
    public bool Class { get; set; }

    [JsonPropertyName("tags")]
    public List<string> Tags { get; set; }

    [JsonPropertyName("address")]
    public Address Address { get; set; }

    [JsonPropertyName("orders")]
    public List<Order> Orders { get; set; }
}

public class Address
{
    [JsonPropertyName("zip")]
    public object? Zip { get; set; }
}

public class Order
{
    [JsonPropertyName("id")]
    public long Id { get; set; }

    [JsonPropertyName("total")]
    public double Total { get; set; }

    [JsonPropertyName("note")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Note { get; set; }
}
"###;

    const JAVA: &str = r###"import com.fasterxml.jackson.annotation.JsonInclude;
import com.fasterxml.jackson.annotation.JsonProperty;
import java.util.List;

public class Root {
    public long id;
    @JsonProperty("first-name")
    public String firstName;
    @JsonProperty("class")
    public boolean class_;
    public List<String> tags;
    public Address address;
    public List<Order> orders;

    public static class Address {
        public Object zip;
    }

    public static class Order {
        public long id;
        public double total;
        @JsonInclude(JsonInclude.Include.NON_NULL)
        public String note;
    }
}
"###;

    const GO: &str = r###"type Root struct {
	ID        int64    `json:"id"`
	FirstName string   `json:"first-name"`
	Class     bool     `json:"class"`
	Tags      []string `json:"tags"`
	Address   Address  `json:"address"`
	Orders    []Order  `json:"orders"`
}

type Address struct {
	Zip any `json:"zip"`
}

type Order struct {
	ID    int64   `json:"id"`
	Total float64 `json:"total"`
	Note  *string `json:"note,omitempty"`
}
"###;

    const RUST: &str = r###"use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Root {
    pub id: i64,
    #[serde(rename = "first-name")]
    pub first_name: String,
    pub class: bool,
    pub tags: Vec<String>,
    pub address: Address,
    pub orders: Vec<Order>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Address {
    pub zip: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: i64,
    pub total: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
"###;

    const PYTHON: &str = r###"from __future__ import annotations

import dataclasses
from typing import Any, List, Optional


@dataclasses.dataclass
class Root:
    id: int
    first_name: str = dataclasses.field(metadata={"json": "first-name"})
    class_: bool = dataclasses.field(metadata={"json": "class"})
    tags: List[str]
    address: Address
    orders: List[Order]


@dataclasses.dataclass
class Address:
    zip: Any


@dataclasses.dataclass
class Order:
    id: int
    total: float
    note: Optional[str] = None
"###;

    const KOTLIN: &str = r###"import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable
data class Root(
    val id: Long,
    @SerialName("first-name")
    val firstName: String,
    @SerialName("class")
    val class_: Boolean,
    val tags: List<String>,
    val address: Address,
    val orders: List<Order>
)

@Serializable
data class Address(
    val zip: JsonElement?
)

@Serializable
data class Order(
    val id: Long,
    val total: Double,
    val note: String? = null
)
"###;

    fn code(json: &str, language: Language, root: &str) -> String {
        generate_code(json, language, root).unwrap()
    }

    #[test]
    fn generates_hand_checked_types_for_every_language() {
        for (language, expected) in [
            (Language::TypeScript, TYPESCRIPT),
            (Language::CSharp, CSHARP),
            (Language::Java, JAVA),
            (Language::Go, GO),
            (Language::Rust, RUST),
            (Language::Python, PYTHON),
            (Language::Kotlin, KOTLIN),
        ] {
            assert_eq!(code(SAMPLE, language, ""), expected, "{language:?}");
        }
    }

    #[test]
    fn merges_array_elements_into_optional_and_nullable_fields() {
        let json = r#"[{"a": 1, "b": null, "c": "x"}, {"a": 2.5, "b": "y"}]"#;
        assert_eq!(
            code(json, Language::TypeScript, ""),
            "export type Root = RootElement[];\n\nexport interface RootElement {\n    a: number;\n    b: string | null;\n    c?: string;\n}\n"
        );
        assert_eq!(
            code(json, Language::Rust, ""),
            "use serde::{Deserialize, Serialize};\n\npub type Root = Vec<RootElement>;\n\n#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\npub struct RootElement {\n    pub a: f64,\n    pub b: Option<String>,\n    #[serde(default, skip_serializing_if = \"Option::is_none\")]\n    pub c: Option<String>,\n}\n"
        );
    }

    #[test]
    fn empty_and_heterogeneous_arrays_become_any() {
        let json = r#"{"empty": [], "mixed": [1, "a"], "matrix": [[1], [null]]}"#;
        assert_eq!(
            code(json, Language::Go, ""),
            "type Root struct {\n\tEmpty  []any      `json:\"empty\"`\n\tMixed  []any      `json:\"mixed\"`\n\tMatrix [][]*int64 `json:\"matrix\"`\n}\n"
        );
        assert_eq!(
            code(json, Language::TypeScript, ""),
            "export interface Root {\n    empty: any[];\n    mixed: any[];\n    matrix: (number | null)[][];\n}\n"
        );
    }

    #[test]
    fn primitive_root_becomes_an_alias() {
        assert_eq!(
            code("42", Language::TypeScript, "Answer"),
            "export type Answer = number;\n"
        );
        assert_eq!(code("42", Language::Kotlin, ""), "typealias Root = Long\n");
        assert_eq!(
            code("[1.5]", Language::Python, ""),
            "from typing import List\n\n\nRoot = List[float]\n"
        );
        assert_eq!(code("\"a\"", Language::CSharp, ""), "// Root: string\n");
        assert_eq!(code("true", Language::Java, ""), "// Root: boolean\n");
    }

    #[test]
    fn nested_name_collisions_get_the_parent_prefix_and_identical_shapes_are_shared() {
        let json = r#"{"address": {"street": "a"}, "manager": {"address": {"city": "b"}}, "home": {"address": {"street": "c"}}}"#;
        let output = code(json, Language::TypeScript, "");
        assert!(output.contains("export interface Address {\n    street: string;\n}"));
        assert!(output.contains("export interface ManagerAddress {\n    city: string;\n}"));
        assert!(output.contains("export interface Home {\n    address: Address;\n}"));
        assert_eq!(output.matches("interface").count(), 5);
    }

    #[test]
    fn invalid_and_reserved_identifiers_are_renamed() {
        let json = r#"{"2fa": 1, "type": 2, "userID": 3, "a-b": 4, "a_b": 5, "list": {"x": 1}, "$": 6}"#;
        assert_eq!(
            code(json, Language::Rust, ""),
            "use serde::{Deserialize, Serialize};\n\n#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\npub struct Root {\n    #[serde(rename = \"2fa\")]\n    pub the_2fa: i64,\n    #[serde(rename = \"type\")]\n    pub type_: i64,\n    #[serde(rename = \"userID\")]\n    pub user_id: i64,\n    #[serde(rename = \"a-b\")]\n    pub a_b: i64,\n    #[serde(rename = \"a_b\")]\n    pub a_b2: i64,\n    pub list: ListType,\n    #[serde(rename = \"$\")]\n    pub field: i64,\n}\n\n#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\npub struct ListType {\n    pub x: i64,\n}\n"
        );
        let go = code(json, Language::Go, "");
        assert!(go.contains(
            "\tThe2fa int64    `json:\"2fa\"`\n\tType   int64    `json:\"type\"`\n\tUserID int64    `json:\"userID\"`"
        ));
        let backtick = code(r#"{"a`b": 1, "c": 2}"#, Language::Go, "");
        assert!(backtick.contains(r#"int64 "json:\"a`b\"""#), "{backtick}");
        assert!(backtick.contains(r#"int64 `json:"c"`"#), "{backtick}");
        let kotlin = code(r#"{"price$": 1, "when": 2}"#, Language::Kotlin, "");
        assert!(kotlin.contains(
            "    @SerialName(\"price\\$\")\n    val price: Long,\n    @SerialName(\"when\")\n    val when_: Long\n"
        ));
    }

    #[test]
    fn root_type_name_is_sanitized() {
        assert!(code("{}", Language::CSharp, "my order").contains("public class MyOrder\n{\n}"));
        assert_eq!(
            code("{}", Language::Kotlin, ""),
            "import kotlinx.serialization.Serializable\n\n@Serializable\nclass Root\n"
        );
        assert_eq!(
            code("{}", Language::Rust, "list"),
            "use serde::{Deserialize, Serialize};\n\n#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\npub struct ListType {}\n"
        );
    }

    #[test]
    fn splits_words_like_identifiers() {
        assert_eq!(words("HTTPServerURL"), ["HTTP", "Server", "URL"]);
        assert_eq!(words("first-name"), ["first", "name"]);
        assert_eq!(words("v2Name"), ["v2", "Name"]);
        assert_eq!(words("1st place"), ["the", "1st", "place"]);
        assert_eq!(words("--"), ["field"]);
        assert_eq!(singularize("categories"), "category");
        assert_eq!(singularize("boxes"), "box");
        assert_eq!(singularize("orders"), "order");
        assert_eq!(singularize("data"), "dataItem");
    }

    #[test]
    fn invoke_reports_invalid_json_and_ignores_empty_input() {
        let response = invoke("generate", serde_json::json!({"json": "{", "language": "go"})).unwrap();
        assert_eq!(response, serde_json::json!({"output": "", "error": "InvalidJson"}));
        let response = invoke("generate", serde_json::json!({"json": "  "})).unwrap();
        assert_eq!(response, serde_json::json!({"output": "", "error": null}));
        let response = invoke(
            "generate",
            serde_json::json!({"json": "{\"a\":1}", "language": "csharp", "rootTypeName": "Thing"}),
        )
        .unwrap();
        assert!(response["output"].as_str().unwrap().contains("public class Thing"));
    }

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_parses_languages_and_root_name() {
        let cli = TestCli::try_parse_from(["jsontypes", "-i", "{}", "-l", "Kotlin", "-r", "Thing"]).unwrap();
        assert_eq!(cli.args.language, Language::Kotlin);
        assert_eq!(cli.args.root, "Thing");
        let cli = TestCli::try_parse_from(["jsontypes", "--input", "{}", "--language", "cs"]).unwrap();
        assert_eq!(cli.args.language, Language::CSharp);
        let cli = TestCli::try_parse_from(["jsontypes", "-i", "{}"]).unwrap();
        assert_eq!(
            (cli.args.language, cli.args.root.as_str()),
            (Language::TypeScript, "Root")
        );
    }

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("devboys-json-to-code-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn available(program: &str) -> bool {
        Command::new(program)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    }

    /// The generated dataclasses must load and accept the sample, with renamed keys taken from the field metadata.
    #[test]
    fn python_runs_the_generated_dataclasses() {
        if !available("python3") {
            return;
        }
        let dir = scratch_dir("python");
        std::fs::write(dir.join("generated.py"), PYTHON).unwrap();
        let script = r#"
import dataclasses, json, sys, typing
sys.path.insert(0, sys.argv[1])
import generated
def build(tp, data):
    if dataclasses.is_dataclass(tp):
        hints = typing.get_type_hints(tp, vars(generated))
        return tp(**{f.name: build(hints[f.name], data[f.metadata.get("json", f.name)])
                     for f in dataclasses.fields(tp) if f.metadata.get("json", f.name) in data})
    if typing.get_origin(tp) is list:
        return [build(typing.get_args(tp)[0], x) for x in data]
    return data
root = build(generated.Root, json.loads(sys.argv[2]))
assert root.first_name == "Ann" and root.class_ is True and root.orders[0].note is None and root.orders[1].note == "gift"
"#;
        let output = Command::new("python3")
            .args(["-I", "-c", script, dir.to_str().unwrap(), SAMPLE])
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    /// Compiles the generated classes against minimal stand-ins for the two Jackson annotations they use.
    #[test]
    fn javac_compiles_the_generated_classes() {
        if !available("javac") {
            return;
        }
        let dir = scratch_dir("java");
        let annotations = dir.join("com/fasterxml/jackson/annotation");
        std::fs::create_dir_all(&annotations).unwrap();
        std::fs::write(
            annotations.join("JsonProperty.java"),
            "package com.fasterxml.jackson.annotation;\npublic @interface JsonProperty { String value(); }\n",
        )
        .unwrap();
        std::fs::write(
            annotations.join("JsonInclude.java"),
            "package com.fasterxml.jackson.annotation;\npublic @interface JsonInclude { Include value(); enum Include { NON_NULL } }\n",
        )
        .unwrap();
        std::fs::write(dir.join("Root.java"), JAVA).unwrap();
        let output = Command::new("javac")
            .current_dir(&dir)
            .args(["-d", "out", "-sourcepath", ".", "Root.java"])
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    /// Type-checks the generated interfaces against the sample with the app's TypeScript compiler.
    #[test]
    fn tsc_accepts_the_sample_as_the_generated_interface() {
        let tsc = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../app/node_modules/.bin")
            .join(if cfg!(windows) { "tsc.cmd" } else { "tsc" });
        if !tsc.exists() {
            return;
        }
        let dir = scratch_dir("typescript");
        std::fs::write(
            dir.join("root.ts"),
            format!("{TYPESCRIPT}\nexport const sample: Root = {SAMPLE};\n"),
        )
        .unwrap();
        let output = Command::new(&tsc)
            .current_dir(&dir)
            .args(["--noEmit", "--strict", "root.ts"])
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    }
}
