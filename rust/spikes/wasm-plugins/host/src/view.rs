//! The declarative view schema, version 1. These types are its definition: a plugin's `view()` JSON must
//! deserialize into [`View`], and the host kit renders it.
//!
//! The model is stateless binding. The host owns all view state as named `fields`. An operation's
//! request is a template over fields; the host re-runs it when a field it reads changes (debounced,
//! latest response wins) or when a button fires it. Output controls read the latest response.
//!
//! Wherever a [`Value`] is expected, a string starting with `$` is a binding:
//! - `$<field>`: a field's value. A file field also has `$<field>.name` and `$<field>.stem`.
//! - `$<op>.response.<a>.<b>`: a member of the operation's latest response.
//! - `$<op>.busy`, `$<op>.error`: whether it is running, and its error message.
//! - `$incoming.data`, `$incoming.dataType`: what smart detection handed over.
//!
//! A string containing `${...}` is a template, for example `${input.stem:image}-protanopia.png`, where
//! `:image` is the fallback. Every other string is a literal. Every `title`, `description` and `text`
//! is a key in the plugin's strings, never displayed text.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub version: u32,
    pub fields: BTreeMap<String, Field>,
    #[serde(default)]
    pub operations: BTreeMap<String, Operation>,
    /// Smart-detection hand-over: for each accepted data type, the fields to set.
    #[serde(default)]
    pub incoming: BTreeMap<String, BTreeMap<String, Value>>,
    pub root: Control,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Field {
    #[serde(default)]
    pub default: Value,
    /// A setting key: the value survives restarts, like the original `SettingDefinition`.
    pub persist: Option<String>,
    /// A file field holds `{ "file": <handle> }` or `{ "base64": ... }`; the host mints the handle.
    #[serde(default)]
    pub file: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Operation {
    /// A JSON template whose `$` bindings are filled from fields.
    pub request: Value,
    #[serde(default)]
    pub trigger: Trigger,
    #[serde(default)]
    pub debounce_ms: u32,
    /// Run only while this holds, for example while a file is selected.
    pub when: Option<Condition>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    /// Re-run when a field the request reads changes. Only for operations whose output depends on
    /// nothing but the request.
    #[default]
    Change,
    /// Run when a button names it.
    Action,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub enum Condition {
    Eq(Value, Value),
    Not(Box<Condition>),
    /// Non-null, non-empty and not false.
    Present(Value),
}

/// A host-side state change, run without calling the plugin.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Effect {
    pub set: BTreeMap<String, Value>,
    #[serde(default)]
    pub unless: Option<Condition>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Choice {
    pub value: Value,
    /// Defaults to the host's own On and Off texts on a switch.
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Control {
    Stack {
        #[serde(default)]
        horizontal: bool,
        children: Vec<Control>,
        #[serde(default)]
        fill: bool,
        visible: Option<Condition>,
    },
    /// Equal columns, filled row by row.
    Grid { columns: u32, children: Vec<Control>, visible: Option<Condition> },
    Label { text: String },
    SettingGroup { icon: Option<String>, title: String, description: Option<String>, control: Option<Box<Control>>, children: Vec<Control> },
    Setting { title: String, description: Option<String>, control: Box<Control> },
    /// A two-state switch over a field holding one of two values.
    Switch {
        field: String,
        on: Choice,
        off: Choice,
        #[serde(default)]
        on_change: Vec<Effect>,
    },
    Select { field: String, options: Vec<Choice> },
    /// Editable when bound to `field`, read-only when it shows `value`.
    TextEditor {
        title: String,
        field: Option<String>,
        value: Option<Value>,
        /// Response values that are string keys to translate, such as `InvalidBase64`.
        #[serde(default)]
        translate_values: Vec<String>,
        wrap: Option<Selected>,
        language: Option<String>,
        #[serde(default)]
        fill: bool,
    },
    FileSelector {
        field: String,
        extensions: Vec<String>,
        /// Also accept a clipboard image, stored as `{ "base64": <png> }`.
        #[serde(default)]
        paste_image: bool,
    },
    ImageViewer { title: String, value: Value, file_name: String },
    InfoBar { severity: String, message: Value, visible: Option<Condition> },
    /// An indeterminate progress bar with a cancel button that runs `on_cancel`.
    Progress {
        visible: Condition,
        #[serde(default)]
        on_cancel: Vec<Effect>,
    },
    Button { text: String, run: String },
}

/// A value chosen by a condition.
#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Selected {
    Fixed(String),
    When {
        #[serde(rename = "if")]
        condition: Condition,
        then: String,
        #[serde(rename = "else")]
        otherwise: String,
    },
}

impl View {
    pub fn parse(json: &str) -> serde_json::Result<View> {
        serde_json::from_str(json)
    }

    /// Every field a control or operation names must be declared, so a typo fails at install time.
    pub fn undeclared_fields(&self) -> Vec<String> {
        let mut names = Vec::new();
        collect_fields(&self.root, &mut names);
        for operation in self.operations.values() {
            collect_bindings(&operation.request, &mut names);
        }
        names
            .into_iter()
            .filter(|name| !self.fields.contains_key(name) && !self.operations.contains_key(name) && name != "incoming")
            .collect()
    }
}

fn collect_fields(control: &Control, names: &mut Vec<String>) {
    match control {
        Control::Stack { children, .. } | Control::Grid { children, .. } => {
            children.iter().for_each(|child| collect_fields(child, names))
        }
        Control::SettingGroup { control, children, .. } => {
            control.iter().for_each(|child| collect_fields(child, names));
            children.iter().for_each(|child| collect_fields(child, names));
        }
        Control::Setting { control, .. } => collect_fields(control, names),
        Control::Switch { field, .. } | Control::Select { field, .. } | Control::FileSelector { field, .. } => {
            names.push(field.clone())
        }
        Control::TextEditor { field, value, .. } => {
            names.extend(field.clone());
            value.iter().for_each(|value| collect_bindings(value, names));
        }
        Control::ImageViewer { value, .. } | Control::InfoBar { message: value, .. } => collect_bindings(value, names),
        Control::Label { .. } | Control::Progress { .. } | Control::Button { .. } => {}
    }
}

/// The first path segment of every `$` binding in `value`.
fn collect_bindings(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::String(text) if text.starts_with('$') => {
            names.push(text[1..].split('.').next().unwrap_or_default().to_owned())
        }
        Value::Array(items) => items.iter().for_each(|item| collect_bindings(item, names)),
        Value::Object(members) => members.values().for_each(|member| collect_bindings(member, names)),
        _ => {}
    }
}
